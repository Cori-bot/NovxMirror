#ifndef NOVX_MINIMAL_DNS_SD_H
#define NOVX_MINIMAL_DNS_SD_H
#include <stdint.h>
typedef union _TXTRecordRef_t {
    char PrivateData[16];
    char *ForceNaturalAlignment;
} TXTRecordRef;
#endif
