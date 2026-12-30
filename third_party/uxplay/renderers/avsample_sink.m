// avsample_sink.m — custom macOS video sink (Plan B + NOVX v3 optimizations).
//
// Bypasses GStreamer's buggy applemedia sinks (avsamplebufferlayersink UAF on
// caps-change, osxvideosink teardown deadlock): we pull decoded NV12 frames from
// an `appsink` (video_renderer.c) and feed them to OUR OWN
// AVSampleBufferDisplayLayer, hosted in the app's NSView.
//
// NOVX v3 optimizations:
//   - Reuses a CVPixelBufferPool per (width, height) instead of allocating a
//     fresh IOSurface + CVPixelBuffer on every frame at 60/120 fps.
//   - Exposes thread-safe on-demand RGBA snapshot capture for native PNG
//     screenshots with zero per-frame copy cost when idle.
//
// Compiled as Objective-C (ARC) into the `renderers` lib; exposed to the C TU
// video_renderer.c via the small C ABI below.

#import <AVFoundation/AVFoundation.h>
#import <AppKit/AppKit.h>
#import <CoreVideo/CoreVideo.h>
#import <CoreMedia/CoreMedia.h>
#import <pthread.h>
#import <stdatomic.h>
#import <stdint.h>
#import <stdlib.h>
#import <string.h>

// --- C ABI (called from video_renderer.c) -------------------------------------
void *avlayer_sink_create(void *nsview_ptr);
void  avlayer_sink_enqueue_nv12(void *sink, const unsigned char *y, unsigned long y_stride,
                                const unsigned char *uv, unsigned long uv_stride,
                                int width, int height);
int   avlayer_sink_grab_rgba(void *sink, uint8_t **out_rgba, int *out_width, int *out_height);
void  avlayer_sink_destroy(void *sink);

typedef struct AVLayerSink {
    // CFBridgingRetain'd AVSampleBufferDisplayLayer. _Atomic because create()
    // publishes it from the main queue while the GStreamer streaming thread is
    // already calling enqueue().
    _Atomic(void *) layer;

    // Reusable CVPixelBufferPool (owned exclusively by the GStreamer streaming thread).
    CVPixelBufferPoolRef pool;
    int pool_width;
    int pool_height;

    // On-demand screenshot handoff (zero cost until grab_rgba sets cap_requested).
    pthread_mutex_t cap_mu;
    pthread_cond_t  cap_cv;
    _Atomic int     cap_requested;
    int             cap_ready;
    uint8_t        *cap_rgba;
    int             cap_w;
    int             cap_h;
    int             destroyed;
} AVLayerSink;

static inline uint8_t clamp_u8(int v) {
    return (uint8_t)(v < 0 ? 0 : (v > 255 ? 255 : v));
}

// BT.709 video-range NV12 -> tightly packed RGBA8888 (runs only on screenshot).
static uint8_t *nv12_to_rgba(const unsigned char *y_plane, unsigned long y_stride,
                             const unsigned char *uv_plane, unsigned long uv_stride,
                             int width, int height) {
    size_t total = (size_t)width * (size_t)height * 4;
    uint8_t *rgba = (uint8_t *)malloc(total);
    if (!rgba) return NULL;

    for (int row = 0; row < height; row++) {
        const unsigned char *yr = y_plane + (unsigned long)row * y_stride;
        const unsigned char *uvr = uv_plane + (unsigned long)(row / 2) * uv_stride;
        uint8_t *dst = rgba + (size_t)row * (size_t)width * 4;
        for (int col = 0; col < width; col++) {
            int y = (int)yr[col] - 16;
            if (y < 0) y = 0;
            int uv_idx = (col & ~1);
            int u = (int)uvr[uv_idx] - 128;
            int v = (int)uvr[uv_idx + 1] - 128;

            int c = 298 * y;
            int r = (c + 459 * v + 128) >> 8;
            int g = (c - 55 * u - 136 * v + 128) >> 8;
            int b = (c + 541 * u + 128) >> 8;

            dst[col * 4 + 0] = clamp_u8(r);
            dst[col * 4 + 1] = clamp_u8(g);
            dst[col * 4 + 2] = clamp_u8(b);
            dst[col * 4 + 3] = 255;
        }
    }
    return rgba;
}

static CVPixelBufferPoolRef ensure_pool(AVLayerSink *s, int width, int height) {
    if (s->pool && s->pool_width == width && s->pool_height == height) {
        return s->pool;
    }
    if (s->pool) {
        CVPixelBufferPoolRelease(s->pool);
        s->pool = NULL;
    }
    @autoreleasepool {
        NSDictionary *poolAttrs = @{
            (id)kCVPixelBufferPoolMinimumBufferCountKey : @4,
        };
        NSDictionary *pbAttrs = @{
            (id)kCVPixelBufferPixelFormatTypeKey : @(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange),
            (id)kCVPixelBufferWidthKey : @(width),
            (id)kCVPixelBufferHeightKey : @(height),
            (id)kCVPixelBufferIOSurfacePropertiesKey : @{},
        };
        CVPixelBufferPoolRef pool = NULL;
        CVReturn rc = CVPixelBufferPoolCreate(kCFAllocatorDefault,
                                              (__bridge CFDictionaryRef)poolAttrs,
                                              (__bridge CFDictionaryRef)pbAttrs,
                                              &pool);
        if (rc == kCVReturnSuccess && pool) {
            s->pool = pool;
            s->pool_width = width;
            s->pool_height = height;
        }
    }
    return s->pool;
}

void *avlayer_sink_create(void *nsview_ptr) {
    if (!nsview_ptr) return NULL;
    AVLayerSink *s = (AVLayerSink *)calloc(1, sizeof(AVLayerSink));
    if (!s) return NULL;
    pthread_mutex_init(&s->cap_mu, NULL);
    pthread_cond_init(&s->cap_cv, NULL);

    NSView *view = (__bridge NSView *)nsview_ptr;
    void (^build)(void) = ^{
        AVSampleBufferDisplayLayer *layer = [[AVSampleBufferDisplayLayer alloc] init];
        layer.videoGravity = AVLayerVideoGravityResizeAspect;
        view.wantsLayer = YES;
        CALayer *backing = view.layer;
        backing.backgroundColor = CGColorGetConstantColor(kCGColorBlack);
        layer.frame = view.bounds;
        layer.backgroundColor = CGColorGetConstantColor(kCGColorBlack);
        layer.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
        [backing addSublayer:layer];
        s->layer = (void *)CFBridgingRetain(layer);
    };
    if ([NSThread isMainThread]) {
        build();
    } else {
        dispatch_async(dispatch_get_main_queue(), build);
    }
    return s;
}

void avlayer_sink_enqueue_nv12(void *sink_, const unsigned char *y, unsigned long y_stride,
                               const unsigned char *uv, unsigned long uv_stride,
                               int width, int height) {
    AVLayerSink *s = (AVLayerSink *)sink_;
    if (!s || !s->layer || !y || !uv || width <= 0 || height <= 0) return;

    // Serve any pending on-demand screenshot request before uploading to GPU.
    if (__builtin_expect(atomic_load_explicit(&s->cap_requested, memory_order_acquire), 0)) {
        pthread_mutex_lock(&s->cap_mu);
        if (atomic_load_explicit(&s->cap_requested, memory_order_relaxed) && !s->cap_ready) {
            if (s->cap_rgba) {
                free(s->cap_rgba);
                s->cap_rgba = NULL;
            }
            s->cap_rgba = nv12_to_rgba(y, y_stride, uv, uv_stride, width, height);
            s->cap_w = width;
            s->cap_h = height;
            s->cap_ready = 1;
            atomic_store_explicit(&s->cap_requested, 0, memory_order_release);
            pthread_cond_broadcast(&s->cap_cv);
        }
        pthread_mutex_unlock(&s->cap_mu);
    }

    AVSampleBufferDisplayLayer *layer = (__bridge AVSampleBufferDisplayLayer *)s->layer;
    if (layer.status == AVQueuedSampleBufferRenderingStatusFailed) {
        [layer flush];
    }

    CVPixelBufferRef pb = NULL;
    CVReturn rc = kCVReturnError;
    CVPixelBufferPoolRef pool = ensure_pool(s, width, height);
    if (pool) {
        rc = CVPixelBufferPoolCreatePixelBuffer(kCFAllocatorDefault, pool, &pb);
    }
    if (rc != kCVReturnSuccess || !pb) {
        @autoreleasepool {
            NSDictionary *attrs = @{ (id)kCVPixelBufferIOSurfacePropertiesKey : @{} };
            rc = CVPixelBufferCreate(kCFAllocatorDefault, width, height,
                                     kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
                                     (__bridge CFDictionaryRef)attrs, &pb);
        }
    }
    if (rc != kCVReturnSuccess || !pb) return;

    if (CVPixelBufferLockBaseAddress(pb, 0) != kCVReturnSuccess) {
        CVPixelBufferRelease(pb);
        return;
    }
    unsigned char *dy = (unsigned char *)CVPixelBufferGetBaseAddressOfPlane(pb, 0);
    unsigned long dys = CVPixelBufferGetBytesPerRowOfPlane(pb, 0);
    if (dys == y_stride && (unsigned long)width == y_stride) {
        memcpy(dy, y, (size_t)height * (size_t)width);
    } else {
        for (int row = 0; row < height; row++) {
            memcpy(dy + (unsigned long)row * dys, y + (unsigned long)row * y_stride, (size_t)width);
        }
    }
    unsigned char *duv = (unsigned char *)CVPixelBufferGetBaseAddressOfPlane(pb, 1);
    unsigned long duvs = CVPixelBufferGetBytesPerRowOfPlane(pb, 1);
    int uv_rows = height / 2;
    if (duvs == uv_stride && (unsigned long)width == uv_stride) {
        memcpy(duv, uv, (size_t)uv_rows * (size_t)width);
    } else {
        for (int row = 0; row < uv_rows; row++) {
            memcpy(duv + (unsigned long)row * duvs, uv + (unsigned long)row * uv_stride, (size_t)width);
        }
    }
    CVPixelBufferUnlockBaseAddress(pb, 0);

    CMVideoFormatDescriptionRef fmt = NULL;
    if (CMVideoFormatDescriptionCreateForImageBuffer(kCFAllocatorDefault, pb, &fmt) != noErr || !fmt) {
        CVPixelBufferRelease(pb);
        return;
    }

    CMSampleTimingInfo timing = { kCMTimeInvalid, kCMTimeInvalid, kCMTimeInvalid };
    CMSampleBufferRef sb = NULL;
    OSStatus st = CMSampleBufferCreateReadyWithImageBuffer(kCFAllocatorDefault, pb, fmt, &timing, &sb);
    if (st == noErr && sb) {
        CFArrayRef atts = CMSampleBufferGetSampleAttachmentsArray(sb, true);
        if (atts && CFArrayGetCount(atts) > 0) {
            CFMutableDictionaryRef d = (CFMutableDictionaryRef)CFArrayGetValueAtIndex(atts, 0);
            CFDictionarySetValue(d, kCMSampleAttachmentKey_DisplayImmediately, kCFBooleanTrue);
        }
        [layer enqueueSampleBuffer:sb];
        CFRelease(sb);
    }
    CFRelease(fmt);
    CVPixelBufferRelease(pb);
}

int avlayer_sink_grab_rgba(void *sink_, uint8_t **out_rgba, int *out_width, int *out_height) {
    AVLayerSink *s = (AVLayerSink *)sink_;
    if (!s || !out_rgba || !out_width || !out_height) return -1;

    pthread_mutex_lock(&s->cap_mu);
    if (s->destroyed) {
        pthread_mutex_unlock(&s->cap_mu);
        return -2;
    }
    if (s->cap_rgba) {
        free(s->cap_rgba);
        s->cap_rgba = NULL;
    }
    s->cap_ready = 0;
    atomic_store_explicit(&s->cap_requested, 1, memory_order_release);

    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    ts.tv_sec += 1; // wait up to 1s for the next incoming frame
    while (!s->cap_ready && !s->destroyed) {
        int wr = pthread_cond_timedwait(&s->cap_cv, &s->cap_mu, &ts);
        if (wr != 0) break;
    }

    int rc = -3;
    if (s->cap_ready && s->cap_rgba) {
        *out_rgba = s->cap_rgba;
        *out_width = s->cap_w;
        *out_height = s->cap_h;
        s->cap_rgba = NULL;
        s->cap_ready = 0;
        rc = 0;
    } else {
        atomic_store_explicit(&s->cap_requested, 0, memory_order_release);
    }
    pthread_mutex_unlock(&s->cap_mu);
    return rc;
}

void avlayer_sink_destroy(void *sink_) {
    AVLayerSink *s = (AVLayerSink *)sink_;
    if (!s) return;

    // Wake up any waiting screenshot caller before scheduling main-queue teardown.
    pthread_mutex_lock(&s->cap_mu);
    s->destroyed = 1;
    atomic_store_explicit(&s->cap_requested, 0, memory_order_release);
    if (s->cap_rgba) {
        free(s->cap_rgba);
        s->cap_rgba = NULL;
    }
    pthread_cond_broadcast(&s->cap_cv);
    pthread_mutex_unlock(&s->cap_mu);

    // Release CVPixelBufferPool right here (streaming thread has already stopped).
    if (s->pool) {
        CVPixelBufferPoolRelease(s->pool);
        s->pool = NULL;
    }

    void (^cleanup)(void) = ^{
        void *layer_ref = s->layer;
        s->layer = NULL;
        if (layer_ref) {
            AVSampleBufferDisplayLayer *layer = (AVSampleBufferDisplayLayer *)CFBridgingRelease(layer_ref);
            [layer flush];
            [layer removeFromSuperlayer];
        }
        pthread_cond_destroy(&s->cap_cv);
        pthread_mutex_destroy(&s->cap_mu);
        free(s);
    };
    if ([NSThread isMainThread]) {
        cleanup();
    } else {
        dispatch_async(dispatch_get_main_queue(), cleanup);
    }
}
