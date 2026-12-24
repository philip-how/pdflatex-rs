#pragma once

#include <cstddef>
#include <cstdint>
#include <cstring>

namespace lrs_worker {

inline constexpr uint16_t PROTO_VERSION = 1;

inline constexpr uint8_t HELLO_MAGIC[4] = {'L', 'R', 'S', 'H'};
inline constexpr uint8_t REQ_MAGIC[4]   = {'L', 'R', 'S', 'Q'};
inline constexpr uint8_t RESP_MAGIC[4]  = {'L', 'R', 'S', 'R'};

inline constexpr size_t HELLO_HEADER_BYTES = 16;
inline constexpr size_t REQ_HEADER_BYTES   = 36;
inline constexpr size_t RESP_HEADER_BYTES  = 24;

inline constexpr uint16_t REQ_FLAG_VIEWPORT       = 0x0001u;
inline constexpr uint16_t REQ_FLAG_COMPACT_PIXELS = 0x0002u;
inline constexpr uint16_t REQ_FLAG_GRAYSCALE_HINT = 0x0004u;
inline constexpr uint16_t REQ_KNOWN_FLAGS         = REQ_FLAG_VIEWPORT |
                                                    REQ_FLAG_COMPACT_PIXELS |
                                                    REQ_FLAG_GRAYSCALE_HINT;

inline constexpr uint32_t HELLO_FLAG_CAN_RENDER     = 0x0001u;
inline constexpr uint32_t HELLO_FLAG_COMPACT_PIXELS = 0x0002u;
inline constexpr uint32_t HELLO_FLAG_GRAY_HINT      = 0x0004u;
inline constexpr uint32_t HELLO_KNOWN_FLAGS         = HELLO_FLAG_CAN_RENDER |
                                                      HELLO_FLAG_COMPACT_PIXELS |
                                                      HELLO_FLAG_GRAY_HINT;

// Per-child environment opt-ins set by newer clients so default startup keeps
// exact v1 LRSH flags (0x0001) and compact-only clients see exact 0x0003.
inline constexpr const char *ENV_ADVERTISE_COMPACT_PIXELS =
    "PDFLATEX_RS_WORKER_ADVERTISE_COMPACT_PIXELS";
inline constexpr const char *ENV_ADVERTISE_GRAY_HINT =
    "PDFLATEX_RS_WORKER_ADVERTISE_GRAY_HINT";

// Bounds matching crates/pdflatex-rs/src/session/preview_raster.rs defaults.
inline constexpr size_t   MAX_PDF_BYTES     = 32u * 1024u * 1024u;
inline constexpr uint32_t MAX_DPI           = 600u;
inline constexpr uint32_t MAX_WIDTH         = 8192u;
inline constexpr uint32_t MAX_HEIGHT        = 8192u;
inline constexpr size_t   MAX_PIXELS        = 16u * 1024u * 1024u;
inline constexpr size_t   MAX_RGBA_BYTES    = MAX_PIXELS * 4u;
inline constexpr size_t   MAX_ERR_MSG_BYTES = 4096u;

enum class Status : uint16_t {
    Ok              = 0,
    InvalidProtocol = 1,
    InvalidInput    = 2,
    InvalidGeometry = 3,
    RenderFailed    = 4,
    InternalError   = 5,
    OkGray8         = 0x0100,
    OkRgb24         = 0x0200,
};

inline void put_u16_le(uint8_t *dst, uint16_t v) {
    dst[0] = static_cast<uint8_t>(v & 0xffu);
    dst[1] = static_cast<uint8_t>((v >> 8) & 0xffu);
}

inline void put_u32_le(uint8_t *dst, uint32_t v) {
    dst[0] = static_cast<uint8_t>(v & 0xffu);
    dst[1] = static_cast<uint8_t>((v >> 8) & 0xffu);
    dst[2] = static_cast<uint8_t>((v >> 16) & 0xffu);
    dst[3] = static_cast<uint8_t>((v >> 24) & 0xffu);
}

inline uint16_t get_u16_le(const uint8_t *src) {
    return static_cast<uint16_t>(src[0]) |
           (static_cast<uint16_t>(src[1]) << 8);
}

inline uint32_t get_u32_le(const uint8_t *src) {
    return static_cast<uint32_t>(src[0]) |
           (static_cast<uint32_t>(src[1]) << 8) |
           (static_cast<uint32_t>(src[2]) << 16) |
           (static_cast<uint32_t>(src[3]) << 24);
}

struct HelloFrame {
    uint16_t proto_version = PROTO_VERSION;
    uint16_t poppler_major = 0;
    uint16_t poppler_minor = 0;
    uint16_t poppler_micro = 0;
    uint32_t flags         = 0;
};

inline void encode_hello(const HelloFrame &h, uint8_t out[HELLO_HEADER_BYTES]) {
    std::memcpy(out, HELLO_MAGIC, 4);
    put_u16_le(out + 4, h.proto_version);
    put_u16_le(out + 6, h.poppler_major);
    put_u16_le(out + 8, h.poppler_minor);
    put_u16_le(out + 10, h.poppler_micro);
    put_u32_le(out + 12, h.flags);
}

struct RequestHeader {
    uint16_t proto_version = PROTO_VERSION;
    uint16_t flags         = 0;
    uint32_t request_id    = 0;
    uint32_t dpi           = 0;
    uint32_t x             = 0;
    uint32_t y             = 0;
    uint32_t width         = 0;
    uint32_t height        = 0;
    uint32_t pdf_len       = 0;
};

inline bool decode_request_header(const uint8_t in[REQ_HEADER_BYTES], RequestHeader &r) {
    if (std::memcmp(in, REQ_MAGIC, 4) != 0) return false;
    r.proto_version = get_u16_le(in + 4);
    r.flags         = get_u16_le(in + 6);
    r.request_id    = get_u32_le(in + 8);
    r.dpi           = get_u32_le(in + 12);
    r.x             = get_u32_le(in + 16);
    r.y             = get_u32_le(in + 20);
    r.width         = get_u32_le(in + 24);
    r.height        = get_u32_le(in + 28);
    r.pdf_len       = get_u32_le(in + 32);
    return r.proto_version == PROTO_VERSION && ((r.flags & ~REQ_KNOWN_FLAGS) == 0);
}

struct ResponseHeader {
    uint16_t proto_version = PROTO_VERSION;
    uint16_t status        = 0;
    uint32_t request_id    = 0;
    uint32_t width         = 0;
    uint32_t height        = 0;
    uint32_t payload_len   = 0;
};

inline void encode_response_header(const ResponseHeader &r, uint8_t out[RESP_HEADER_BYTES]) {
    std::memcpy(out, RESP_MAGIC, 4);
    put_u16_le(out + 4, r.proto_version);
    put_u16_le(out + 6, r.status);
    put_u32_le(out + 8, r.request_id);
    put_u32_le(out + 12, r.width);
    put_u32_le(out + 16, r.height);
    put_u32_le(out + 20, r.payload_len);
}

}  // namespace lrs_worker
