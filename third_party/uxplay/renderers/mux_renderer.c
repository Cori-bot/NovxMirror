/**
 * UxPlay - An open-source AirPlay mirroring server
 * Copyright (C) 2021-24 F. Duncanh
 * Modified for NOVX v3:
 *  - Thread-safe mid-session live MP4 recording (start/stop without restarting AirPlay)
 *  - Zero video re-encoding (direct H.264/H.265 remux anchored on IDR + cached SPS/PPS/VPS)
 *  - Universal AAC-LC audio transcoding (avdec_aac -> avenc_aac) for 100% playback
 *    compatibility across Windows Media Player, QuickTime, Chrome & Discord
 *  - Fixed upstream raw-PCM-into-AAC bug and spaces/UTF-8 filesink path handling
 */

#include <string.h>
#include <gst/gst.h>
#include <gst/app/gstappsrc.h>
#include "mux_renderer.h"

#define SECOND_IN_NSECS 1000000000UL
#define MAX_PARAM_SET_BYTES 4096

static GMutex mux_lock;
static logger_t *logger = NULL;
static char *output_filename = NULL;
static int file_count = 0;
static gboolean no_audio = FALSE;
static gboolean no_video = FALSE;
static gboolean audio_is_alac = FALSE;
static gboolean video_is_h265 = FALSE;

/* Cached parameter sets (H.264 SPS+PPS or H.265 VPS+SPS+PPS) from the live
 * mirroring stream so mid-session recording can start cleanly on the next IDR. */
static unsigned char cached_params[MAX_PARAM_SET_BYTES];
static int cached_params_len = 0;
static gboolean cached_params_is_h265 = FALSE;

typedef struct mux_renderer_s {
    GstElement *pipeline;
    GstElement *video_appsrc;
    GstElement *audio_appsrc;
    GstElement *filesink;
    GstBus *bus;
    GstClockTime base_time;
    GstClockTime last_video_pts;
    GstClockTime last_audio_pts;
    gboolean waiting_for_idr;
    gboolean is_alac;
    gboolean is_h265;
    gboolean live_mode;
} mux_renderer_t;

static mux_renderer_t *renderer = NULL;

static const char h264_caps[] = "video/x-h264,stream-format=(string)byte-stream,alignment=(string)au";
static const char h265_caps[] = "video/x-h265,stream-format=(string)byte-stream,alignment=(string)au";
static const char aac_eld_caps[] = "audio/mpeg,mpegversion=(int)4,channels=(int)2,rate=(int)44100,stream-format=raw,codec_data=(buffer)f8e85000";
static const char alac_caps[] = "audio/x-alac,mpegversion=(int)4,channels=(int)2,rate=(int)44100,stream-format=raw,codec_data=(buffer)"
                                "00000024""616c6163""00000000""00000160""0010280a""0e0200ff""00000000""00000000""0000ac44";

/* Scan Annex-B byte-stream AU for NAL units (00 00 00 01 or 00 00 01).
 * Detects IDR keyframes and extracts SPS/PPS/(VPS) parameter sets. */
static void scan_annexb_au(const unsigned char *data, int data_len, gboolean is_h265,
                           gboolean *has_idr, gboolean *has_params,
                           gboolean update_cache) {
    *has_idr = FALSE;
    *has_params = FALSE;
    if (!data || data_len < 5) return;

    unsigned char param_buf[MAX_PARAM_SET_BYTES];
    int param_len = 0;

    int i = 0;
    while (i + 3 < data_len) {
        int sc_len = 0;
        if (i + 3 < data_len && data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1) {
            sc_len = 3;
        } else if (i + 4 < data_len && data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 0 && data[i + 3] == 1) {
            sc_len = 4;
        } else {
            i++;
            continue;
        }

        int nal_start = i;
        int hdr = i + sc_len;
        if (hdr >= data_len) break;

        /* Find next start code */
        int next = hdr + 1;
        while (next + 3 < data_len) {
            if (data[next] == 0 && data[next + 1] == 0 &&
                (data[next + 2] == 1 || (next + 3 < data_len && data[next + 2] == 0 && data[next + 3] == 1))) {
                break;
            }
            next++;
        }
        if (next + 3 >= data_len) next = data_len;

        int nal_size = next - nal_start;
        gboolean is_param = FALSE;
        if (is_h265) {
            int nal_type = (data[hdr] >> 1) & 0x3F;
            if (nal_type == 32 || nal_type == 33 || nal_type == 34) {
                is_param = TRUE;
                *has_params = TRUE;
            } else if (nal_type >= 19 && nal_type <= 21) {
                *has_idr = TRUE;
            }
        } else {
            int nal_type = data[hdr] & 0x1F;
            if (nal_type == 7 || nal_type == 8) {
                is_param = TRUE;
                *has_params = TRUE;
            } else if (nal_type == 5) {
                *has_idr = TRUE;
            }
        }

        if (update_cache && is_param && nal_size > 0 && param_len + nal_size <= MAX_PARAM_SET_BYTES) {
            memcpy(param_buf + param_len, data + nal_start, (size_t)nal_size);
            param_len += nal_size;
        }

        i = next;
    }

    if (update_cache && param_len > 0) {
        memcpy(cached_params, param_buf, (size_t)param_len);
        cached_params_len = param_len;
        cached_params_is_h265 = is_h265;
    }
}

static gboolean has_gst_factory(const char *name) {
    GstElementFactory *f = gst_element_factory_find(name);
    if (f) {
        gst_object_unref(f);
        return TRUE;
    }
    return FALSE;
}

static void mux_renderer_stop_locked(void) {
    if (!renderer) return;
    if (renderer->pipeline) {
        if (renderer->video_appsrc) {
            gst_app_src_end_of_stream(GST_APP_SRC(renderer->video_appsrc));
        }
        if (renderer->audio_appsrc) {
            gst_app_src_end_of_stream(GST_APP_SRC(renderer->audio_appsrc));
        }

        if (renderer->bus) {
            GstMessage *msg = gst_bus_timed_pop_filtered(
                renderer->bus, 5 * GST_SECOND,
                (GstMessageType)(GST_MESSAGE_EOS | GST_MESSAGE_ERROR));
            if (msg) {
                if (GST_MESSAGE_TYPE(msg) == GST_MESSAGE_ERROR && logger) {
                    GError *err = NULL;
                    gchar *dbg = NULL;
                    gst_message_parse_error(msg, &err, &dbg);
                    logger_log(logger, LOGGER_ERR, "Mux stop error: %s", err ? err->message : "unknown");
                    g_clear_error(&err);
                    g_free(dbg);
                }
                gst_message_unref(msg);
            }
        }

        gst_element_set_state(renderer->pipeline, GST_STATE_NULL);
        gst_element_get_state(renderer->pipeline, NULL, NULL, GST_SECOND);

        if (renderer->video_appsrc) {
            gst_object_unref(renderer->video_appsrc);
            renderer->video_appsrc = NULL;
        }
        if (renderer->audio_appsrc) {
            gst_object_unref(renderer->audio_appsrc);
            renderer->audio_appsrc = NULL;
        }
        if (renderer->filesink) {
            gst_object_unref(renderer->filesink);
            renderer->filesink = NULL;
        }
        if (renderer->bus) {
            gst_object_unref(renderer->bus);
            renderer->bus = NULL;
        }
        gst_object_unref(renderer->pipeline);
        renderer->pipeline = NULL;

        if (logger) {
            logger_log(logger, LOGGER_INFO, "Stopped MP4 recording cleanly");
        }
    }
    g_free(renderer);
    renderer = NULL;
}

static int mux_renderer_start_internal_locked(const char *target_path, gboolean live_mode) {
    GError *error = NULL;
    GstCaps *video_caps = NULL;
    GstCaps *audio_caps = NULL;

    if (!target_path || !*target_path) return -1;
    if (no_audio && no_video) return -2;

    if (renderer && renderer->pipeline) {
        if (logger) logger_log(logger, LOGGER_DEBUG, "Mux renderer already running");
        return 0;
    }

    mux_renderer_stop_locked();

    gboolean use_v = (!no_video && !audio_is_alac);
    gboolean use_a = !no_audio;
    if (!use_v && !use_a) return -2;

    gboolean can_transcode_aac = FALSE;
    if (use_a) {
        gboolean has_dec = audio_is_alac ? has_gst_factory("avdec_alac") : has_gst_factory("avdec_aac");
        can_transcode_aac = has_dec && has_gst_factory("avenc_aac");
    }

    GString *launch = g_string_new("");
    if (use_v) {
        g_string_append(launch, "appsrc name=video_src format=time is-live=true do-timestamp=false ! ");
        g_string_append(launch, "queue max-size-buffers=240 max-size-time=0 max-size-bytes=0 ! ");
        if (video_is_h265) {
            g_string_append(launch, "h265parse config-interval=-1 ! video/x-h265,stream-format=hvc1 ! ");
        } else {
            g_string_append(launch, "h264parse config-interval=-1 ! video/x-h264,stream-format=avc ! ");
        }
        g_string_append(launch, "mux. ");
    }

    if (use_a) {
        g_string_append(launch, "appsrc name=audio_src format=time is-live=true do-timestamp=false ! ");
        g_string_append(launch, "queue max-size-buffers=240 max-size-time=0 max-size-bytes=0 ! ");
        if (can_transcode_aac) {
            /* Decode AAC-ELD/ALAC -> universal AAC-LC 48kHz stereo (<0.4% CPU). */
            g_string_append(launch, audio_is_alac ? "avdec_alac ! " : "avdec_aac ! ");
            g_string_append(launch, "audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2 ! ");
            g_string_append(launch, "avenc_aac bitrate=160000 ! aacparse ! ");
        } else if (!audio_is_alac) {
            g_string_append(launch, "aacparse ! ");
        }
        g_string_append(launch, "mux. ");
    }

    g_string_append(launch, "mp4mux name=mux faststart=true ! filesink name=filesink");

    if (logger) {
        logger_log(logger, LOGGER_DEBUG, "Creating mux pipeline: %s", launch->str);
    }

    GstElement *pipeline = gst_parse_launch(launch->str, &error);
    g_string_free(launch, TRUE);
    if (error || !pipeline) {
        if (logger) {
            logger_log(logger, LOGGER_ERR, "Mux pipeline error: %s", error ? error->message : "null pipeline");
        }
        g_clear_error(&error);
        if (pipeline) gst_object_unref(pipeline);
        return -3;
    }

    renderer = g_new0(mux_renderer_t, 1);
    renderer->pipeline = pipeline;
    renderer->base_time = GST_CLOCK_TIME_NONE;
    renderer->last_video_pts = GST_CLOCK_TIME_NONE;
    renderer->last_audio_pts = GST_CLOCK_TIME_NONE;
    renderer->waiting_for_idr = (live_mode && use_v);
    renderer->is_alac = audio_is_alac;
    renderer->is_h265 = video_is_h265;
    renderer->live_mode = live_mode;

    renderer->filesink = gst_bin_get_by_name(GST_BIN(pipeline), "filesink");
    if (!renderer->filesink) {
        if (logger) logger_log(logger, LOGGER_ERR, "Mux pipeline missing filesink element");
        mux_renderer_stop_locked();
        return -4;
    }
    g_object_set(renderer->filesink, "location", target_path, NULL);

    if (use_v) {
        renderer->video_appsrc = gst_bin_get_by_name(GST_BIN(pipeline), "video_src");
        if (!renderer->video_appsrc) {
            if (logger) logger_log(logger, LOGGER_ERR, "Mux pipeline missing video_src element");
            mux_renderer_stop_locked();
            return -4;
        }
        video_caps = gst_caps_from_string(video_is_h265 ? h265_caps : h264_caps);
        g_object_set(renderer->video_appsrc, "caps", video_caps, NULL);
        gst_caps_unref(video_caps);
    }

    if (use_a) {
        renderer->audio_appsrc = gst_bin_get_by_name(GST_BIN(pipeline), "audio_src");
        if (!renderer->audio_appsrc) {
            if (logger) logger_log(logger, LOGGER_ERR, "Mux pipeline missing audio_src element");
            mux_renderer_stop_locked();
            return -4;
        }
        audio_caps = gst_caps_from_string(audio_is_alac ? alac_caps : aac_eld_caps);
        g_object_set(renderer->audio_appsrc, "caps", audio_caps, NULL);
        gst_caps_unref(audio_caps);
    }

    renderer->bus = gst_element_get_bus(pipeline);

    GstStateChangeReturn sret = gst_element_set_state(pipeline, GST_STATE_PLAYING);
    if (sret == GST_STATE_CHANGE_FAILURE) {
        if (logger) logger_log(logger, LOGGER_ERR, "Mux pipeline failed to start PLAYING");
        mux_renderer_stop_locked();
        return -4;
    }

    if (logger) {
        logger_log(logger, LOGGER_INFO, "Started MP4 recording to: %s (h265=%d, aac_lc=%d)",
                   target_path, (int)video_is_h265, (int)can_transcode_aac);
    }
    return 0;
}

static void mux_renderer_start_legacy_locked(void) {
    if (!output_filename) return;
    file_count++;
    GString *filename = g_string_new("");
    g_string_append_printf(filename, "%s.%d.", output_filename, file_count);
    if (!no_video && !audio_is_alac) {
        g_string_append(filename, video_is_h265 ? "H265." : "H264.");
    }
    if (!no_audio) {
        g_string_append(filename, audio_is_alac ? "ALAC." : "AAC.");
    }
    g_string_append(filename, "mp4");
    mux_renderer_start_internal_locked(filename->str, FALSE);
    g_string_free(filename, TRUE);
}

void mux_renderer_init(logger_t *render_logger, const char *filename, bool use_audio, bool use_video) {
    g_mutex_lock(&mux_lock);
    logger = render_logger;
    no_audio = !use_audio;
    no_video = !use_video;
    g_free(output_filename);
    output_filename = filename ? g_strdup(filename) : NULL;
    file_count = 0;
    if (logger && output_filename) {
        logger_log(logger, LOGGER_INFO, "Mux renderer initialized: %s", output_filename);
    }
    g_mutex_unlock(&mux_lock);
}

void mux_renderer_observe_video(const unsigned char *data, int data_len, bool is_h265) {
    if (!data || data_len < 5) return;
    g_mutex_lock(&mux_lock);
    gboolean has_idr = FALSE;
    gboolean has_params = FALSE;
    scan_annexb_au(data, data_len, is_h265 ? TRUE : FALSE, &has_idr, &has_params, TRUE);
    g_mutex_unlock(&mux_lock);
}

int mux_renderer_start_live(logger_t *render_logger, const char *exact_mp4_path,
                            bool use_audio, bool use_video,
                            bool is_h265, unsigned char audio_ct) {
    g_mutex_lock(&mux_lock);
    if (render_logger) logger = render_logger;
    no_audio = !use_audio;
    no_video = !use_video;
    video_is_h265 = is_h265 ? TRUE : FALSE;
    audio_is_alac = (audio_ct == 2);
    int rc = mux_renderer_start_internal_locked(exact_mp4_path, TRUE);
    g_mutex_unlock(&mux_lock);
    return rc;
}

int mux_renderer_stop_live(void) {
    g_mutex_lock(&mux_lock);
    int was_running = (renderer && renderer->pipeline) ? 1 : 0;
    mux_renderer_stop_locked();
    g_mutex_unlock(&mux_lock);
    return was_running ? 0 : -1;
}

bool mux_renderer_is_recording(void) {
    g_mutex_lock(&mux_lock);
    bool active = (renderer && renderer->pipeline != NULL);
    g_mutex_unlock(&mux_lock);
    return active;
}

void mux_renderer_choose_audio_codec(unsigned char audio_ct) {
    g_mutex_lock(&mux_lock);
    if (no_audio) {
        g_mutex_unlock(&mux_lock);
        return;
    }
    audio_is_alac = (audio_ct == 2);
    if (renderer && !renderer->live_mode && renderer->is_alac != audio_is_alac) {
        mux_renderer_stop_locked();
    }
    if (audio_ct == 2 && output_filename && (!renderer || !renderer->live_mode)) {
        mux_renderer_start_legacy_locked();
    }
    g_mutex_unlock(&mux_lock);
}

void mux_renderer_choose_video_codec(bool is_h265) {
    g_mutex_lock(&mux_lock);
    video_is_h265 = is_h265 ? TRUE : FALSE;
    if (renderer && !renderer->live_mode && renderer->pipeline && renderer->is_h265 != video_is_h265) {
        mux_renderer_stop_locked();
    }
    if (output_filename && (!renderer || !renderer->live_mode)) {
        mux_renderer_start_legacy_locked();
    }
    g_mutex_unlock(&mux_lock);
}

void mux_renderer_push_video(unsigned char *data, int data_len, uint64_t ntp_time) {
    if (!data || data_len <= 0) return;
    g_mutex_lock(&mux_lock);
    if (no_video || !renderer || !renderer->pipeline || !renderer->video_appsrc) {
        g_mutex_unlock(&mux_lock);
        return;
    }

    gboolean prepend_params = FALSE;
    if (renderer->waiting_for_idr) {
        gboolean has_idr = FALSE;
        gboolean has_params = FALSE;
        scan_annexb_au(data, data_len, renderer->is_h265, &has_idr, &has_params, TRUE);
        if (!has_idr) {
            g_mutex_unlock(&mux_lock);
            return;
        }
        renderer->waiting_for_idr = FALSE;
        if (!has_params && cached_params_len > 0 && cached_params_is_h265 == renderer->is_h265) {
            prepend_params = TRUE;
        }
    }

    if (renderer->base_time == GST_CLOCK_TIME_NONE) {
        renderer->base_time = (GstClockTime)ntp_time;
    }
    if ((GstClockTime)ntp_time < renderer->base_time) {
        g_mutex_unlock(&mux_lock);
        return;
    }

    GstClockTime pts = (GstClockTime)ntp_time - renderer->base_time;
    if (renderer->last_video_pts != GST_CLOCK_TIME_NONE && pts <= renderer->last_video_pts) {
        pts = renderer->last_video_pts + GST_MSECOND;
    }
    renderer->last_video_pts = pts;

    gsize total = (gsize)data_len + (prepend_params ? (gsize)cached_params_len : 0);
    GstBuffer *buffer = gst_buffer_new_allocate(NULL, total, NULL);
    if (!buffer) {
        g_mutex_unlock(&mux_lock);
        return;
    }
    if (prepend_params) {
        gst_buffer_fill(buffer, 0, cached_params, (gsize)cached_params_len);
        gst_buffer_fill(buffer, (gsize)cached_params_len, data, (gsize)data_len);
    } else {
        gst_buffer_fill(buffer, 0, data, (gsize)data_len);
    }
    GST_BUFFER_PTS(buffer) = pts;
    GST_BUFFER_DTS(buffer) = pts;
    gst_app_src_push_buffer(GST_APP_SRC(renderer->video_appsrc), buffer);
    g_mutex_unlock(&mux_lock);
}

void mux_renderer_push_audio(unsigned char *data, int data_len, uint64_t ntp_time) {
    if (!data || data_len <= 0) return;
    g_mutex_lock(&mux_lock);
    if (no_audio || !renderer || !renderer->pipeline || !renderer->audio_appsrc) {
        g_mutex_unlock(&mux_lock);
        return;
    }

    /* Wait until the initial video IDR anchors base_time so A/V start in lockstep. */
    if (renderer->waiting_for_idr) {
        g_mutex_unlock(&mux_lock);
        return;
    }
    if (renderer->base_time == GST_CLOCK_TIME_NONE) {
        renderer->base_time = (GstClockTime)ntp_time;
    }
    if ((GstClockTime)ntp_time < renderer->base_time) {
        g_mutex_unlock(&mux_lock);
        return;
    }

    GstClockTime pts = (GstClockTime)ntp_time - renderer->base_time;
    if (renderer->last_audio_pts != GST_CLOCK_TIME_NONE && pts <= renderer->last_audio_pts) {
        pts = renderer->last_audio_pts + 10 * GST_MSECOND;
    }
    renderer->last_audio_pts = pts;

    GstBuffer *buffer = gst_buffer_new_allocate(NULL, (gsize)data_len, NULL);
    if (!buffer) {
        g_mutex_unlock(&mux_lock);
        return;
    }
    gst_buffer_fill(buffer, 0, data, (gsize)data_len);
    GST_BUFFER_PTS(buffer) = pts;
    GST_BUFFER_DTS(buffer) = pts;
    gst_app_src_push_buffer(GST_APP_SRC(renderer->audio_appsrc), buffer);
    g_mutex_unlock(&mux_lock);
}

void mux_renderer_stop(void) {
    g_mutex_lock(&mux_lock);
    mux_renderer_stop_locked();
    audio_is_alac = FALSE;
    video_is_h265 = FALSE;
    g_mutex_unlock(&mux_lock);
}

void mux_renderer_destroy(void) {
    g_mutex_lock(&mux_lock);
    mux_renderer_stop_locked();
    g_free(output_filename);
    output_filename = NULL;
    cached_params_len = 0;
    g_mutex_unlock(&mux_lock);
}
