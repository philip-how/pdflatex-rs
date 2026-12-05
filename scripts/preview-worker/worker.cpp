#include "protocol.hpp"

#include <poppler-document.h>
#include <poppler-global.h>
#include <poppler-image.h>
#include <poppler-page-renderer.h>
#include <poppler-page.h>
#include <poppler-rectangle.h>
#include <poppler-version.h>

#include <cerrno>
#include <cmath>
#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <fcntl.h>
#include <limits>
#include <memory>
#include <string>
#include <sys/uio.h>
#include <unistd.h>
#include <vector>

namespace {

using namespace lrs_worker;

constexpr size_t WARM_BUF_KEEP_CAP = 4u * 1024u * 1024u;
constexpr size_t MAX_CAPTURED_POPPLER_ERR = 1024u;

struct DebugCapture {
    std::string msg;
    void clear() { msg.clear(); }
};

void poppler_debug_callback(const std::string &text, void *closure) {
    auto *cap = static_cast<DebugCapture *>(closure);
    if (!cap || cap->msg.size() >= MAX_CAPTURED_POPPLER_ERR) return;
    if (!cap->msg.empty()) cap->msg.push_back(';');
    size_t remain = MAX_CAPTURED_POPPLER_ERR - cap->msg.size();
    cap->msg.append(text, 0, remain);
}

enum class ReadResult {
    Ok,
    CleanEof,
    Error,
};

ReadResult read_exact(int fd, uint8_t *buf, size_t len, bool allow_clean_eof_at_zero) {
    size_t off = 0;
    while (off < len) {
        ssize_t n = ::read(fd, buf + off, len - off);
        if (n > 0) {
            off += static_cast<size_t>(n);
            continue;
        }
        if (n == 0) {
            if (allow_clean_eof_at_zero && off == 0) return ReadResult::CleanEof;
            return ReadResult::Error;
        }
        if (errno == EINTR) continue;
        return ReadResult::Error;
    }
    return ReadResult::Ok;
}

bool write_all_iov(int fd, const void *p1, size_t n1, const void *p2, size_t n2) {
    const uint8_t *b1 = static_cast<const uint8_t *>(p1);
    const uint8_t *b2 = static_cast<const uint8_t *>(p2);
    size_t o1 = 0;
    size_t o2 = 0;

    while (o1 < n1 || o2 < n2) {
        struct iovec iov[2];
        int iovcnt = 0;
        if (o1 < n1) {
            iov[iovcnt].iov_base = const_cast<uint8_t *>(b1 + o1);
            iov[iovcnt].iov_len  = n1 - o1;
            ++iovcnt;
        }
        if (o2 < n2) {
            iov[iovcnt].iov_base = const_cast<uint8_t *>(b2 + o2);
            iov[iovcnt].iov_len  = n2 - o2;
            ++iovcnt;
        }
        ssize_t written = ::writev(fd, iov, iovcnt);
        if (written < 0) {
            if (errno == EINTR) continue;
            return false;
        }
        if (written == 0) return false;
        size_t w = static_cast<size_t>(written);
        if (o1 < n1) {
            size_t rem1 = n1 - o1;
            if (w <= rem1) {
                o1 += w;
                continue;
            }
            o1 = n1;
            w -= rem1;
        }
        o2 += w;
    }
    return true;
}

bool send_error(int fd, uint32_t request_id, Status status, const std::string &msg) {
    size_t msg_len = msg.size();
    if (msg_len > MAX_ERR_MSG_BYTES) msg_len = MAX_ERR_MSG_BYTES;
    ResponseHeader hdr;
    hdr.proto_version = PROTO_VERSION;
    hdr.status        = static_cast<uint16_t>(status);
    hdr.request_id    = request_id;
    hdr.width         = 0;
    hdr.height        = 0;
    hdr.payload_len   = static_cast<uint32_t>(msg_len);

    uint8_t raw[RESP_HEADER_BYTES];
    encode_response_header(hdr, raw);
    return write_all_iov(fd, raw, RESP_HEADER_BYTES, msg.data(), msg_len);
}

bool send_rgba(int fd, uint32_t request_id, uint32_t width, uint32_t height,
               const uint8_t *rgba, size_t rgba_len) {
    ResponseHeader hdr;
    hdr.proto_version = PROTO_VERSION;
    hdr.status        = static_cast<uint16_t>(Status::Ok);
    hdr.request_id    = request_id;
    hdr.width         = width;
    hdr.height        = height;
    hdr.payload_len   = static_cast<uint32_t>(rgba_len);

    uint8_t raw[RESP_HEADER_BYTES];
    encode_response_header(hdr, raw);
    return write_all_iov(fd, raw, RESP_HEADER_BYTES, rgba, rgba_len);
}

void maybe_shrink_warm_buf(std::vector<uint8_t> &buf) {
    if (buf.capacity() > WARM_BUF_KEEP_CAP) {
        std::vector<uint8_t>().swap(buf);
    }
}

void convert_rgb24_to_rgba8888(const poppler::image &img, std::vector<uint8_t> &out) {
    const uint32_t width = static_cast<uint32_t>(img.width());
    const uint32_t height = static_cast<uint32_t>(img.height());
    const size_t stride = static_cast<size_t>(img.bytes_per_row());
    const size_t rgba_bytes = static_cast<size_t>(width) * static_cast<size_t>(height) * 4u;
    out.resize(rgba_bytes);

    const uint8_t *base_src = reinterpret_cast<const uint8_t *>(img.const_data());
    uint8_t *base_dst = out.data();
    const size_t dst_stride = static_cast<size_t>(width) * 4u;

    for (uint32_t y = 0; y < height; ++y) {
        const uint8_t *src = base_src + static_cast<size_t>(y) * stride;
        uint8_t *dst = base_dst + static_cast<size_t>(y) * dst_stride;
        for (uint32_t x = 0; x < width; ++x) {
            const uint8_t *p = src + static_cast<size_t>(x) * 3u;
            uint8_t *q = dst + static_cast<size_t>(x) * 4u;
            q[0] = p[0];
            q[1] = p[1];
            q[2] = p[2];
            q[3] = 255u;
        }
    }
}

}  // namespace

int main(int argc, char **argv) {
    if (argc != 1) {
        std::fprintf(stderr, "unexpected argument: %s\n", argv[1]);
        return 2;
    }

    ::signal(SIGPIPE, SIG_IGN);

    // Isolate protocol output fd so library writes to stdout cannot corrupt binary frames.
    const int proto_in = STDIN_FILENO;
    const int proto_out = ::fcntl(STDOUT_FILENO, F_DUPFD_CLOEXEC, 3);
    if (proto_out < 0) {
        std::fprintf(stderr, "failed to dup stdout: %s\n", std::strerror(errno));
        return 3;
    }
    int devnull = ::open("/dev/null", O_WRONLY | O_CLOEXEC);
    if (devnull < 0 || ::dup2(devnull, STDOUT_FILENO) < 0) {
        std::fprintf(stderr, "failed to redirect stdout to /dev/null: %s\n", std::strerror(errno));
        if (devnull >= 0) ::close(devnull);
        return 3;
    }
    ::close(devnull);

    // Strict runtime library version match against compiled Poppler headers.
    const unsigned int v_maj = poppler::version_major();
    const unsigned int v_min = poppler::version_minor();
    const unsigned int v_mic = poppler::version_micro();
    if (v_maj != POPPLER_VERSION_MAJOR ||
        v_min != POPPLER_VERSION_MINOR ||
        v_mic != POPPLER_VERSION_MICRO ||
        v_maj > 65535u || v_min > 65535u || v_mic > 65535u) {
        std::fprintf(stderr,
                     "poppler runtime version mismatch: runtime=%u.%u.%u headers=%u.%u.%u\n",
                     v_maj, v_min, v_mic,
                     POPPLER_VERSION_MAJOR, POPPLER_VERSION_MINOR, POPPLER_VERSION_MICRO);
        return 4;
    }
    if (!poppler::page_renderer::can_render()) {
        std::fprintf(stderr, "poppler::page_renderer::can_render() returned false\n");
        return 5;
    }

    DebugCapture debug_cap;
    poppler::set_debug_error_function(poppler_debug_callback, &debug_cap);

    // Reusable page renderer matching pinned pdftoppm defaults (graphics+text AA on, hinting off).
    poppler::page_renderer renderer;
    renderer.set_paper_color(0xffffffffu);
    renderer.set_image_format(poppler::image::format_rgb24);
    renderer.set_line_mode(poppler::page_renderer::line_default);
    renderer.set_render_hint(poppler::page_renderer::antialiasing, true);
    renderer.set_render_hint(poppler::page_renderer::text_antialiasing, true);
    renderer.set_render_hint(poppler::page_renderer::text_hinting, false);

    // Send startup handshake once Poppler is initialized and ready.
    HelloFrame hello;
    hello.proto_version = PROTO_VERSION;
    hello.poppler_major = static_cast<uint16_t>(v_maj);
    hello.poppler_minor = static_cast<uint16_t>(v_min);
    hello.poppler_micro = static_cast<uint16_t>(v_mic);
    hello.flags         = HELLO_FLAG_CAN_RENDER;

    uint8_t hello_raw[HELLO_HEADER_BYTES];
    encode_hello(hello, hello_raw);
    if (!write_all_iov(proto_out, hello_raw, HELLO_HEADER_BYTES, nullptr, 0)) {
        return 6;
    }

    std::vector<uint8_t> pdf_buf;
    std::vector<uint8_t> rgba_buf;

    for (;;) {
        uint8_t req_raw[REQ_HEADER_BYTES];
        ReadResult rr = read_exact(proto_in, req_raw, REQ_HEADER_BYTES, /*allow_clean_eof_at_zero=*/true);
        if (rr == ReadResult::CleanEof) {
            return 0;
        }
        if (rr != ReadResult::Ok) {
            send_error(proto_out, 0, Status::InvalidProtocol, "truncated request header");
            return 10;
        }

        RequestHeader req;
        if (!decode_request_header(req_raw, req)) {
            send_error(proto_out, 0, Status::InvalidProtocol, "invalid request header magic/version/flags");
            return 11;
        }
        if (req.pdf_len > MAX_PDF_BYTES) {
            send_error(proto_out, req.request_id, Status::InvalidProtocol,
                       "PDF size exceeds MAX_PDF_BYTES; closing worker");
            return 12;
        }

        pdf_buf.resize(req.pdf_len);
        if (req.pdf_len > 0) {
            if (read_exact(proto_in, pdf_buf.data(), req.pdf_len, false) != ReadResult::Ok) {
                send_error(proto_out, req.request_id, Status::InvalidProtocol, "truncated PDF payload");
                return 13;
            }
        }

        // Application-level validation (recoverable; worker stays warm).
        if (req.pdf_len == 0) {
            if (!send_error(proto_out, req.request_id, Status::InvalidInput, "empty PDF payload")) {
                return 14;
            }
            continue;
        }
        if (req.pdf_len < 5 || std::memcmp(pdf_buf.data(), "%PDF-", 5) != 0) {
            if (!send_error(proto_out, req.request_id, Status::InvalidInput,
                            "input bytes do not begin with %PDF- header")) {
                return 14;
            }
            maybe_shrink_warm_buf(pdf_buf);
            continue;
        }
        if (req.dpi == 0 || req.dpi > MAX_DPI) {
            if (!send_error(proto_out, req.request_id, Status::InvalidGeometry,
                            "DPI outside allowed range")) {
                return 14;
            }
            maybe_shrink_warm_buf(pdf_buf);
            continue;
        }

        const bool is_viewport = (req.flags & REQ_FLAG_VIEWPORT) != 0;
        if (is_viewport) {
            constexpr uint64_t kMaxI32 = static_cast<uint64_t>(std::numeric_limits<int32_t>::max());
            if (req.width == 0 || req.height == 0 ||
                req.x > kMaxI32 || req.y > kMaxI32 ||
                req.width > kMaxI32 || req.height > kMaxI32 ||
                static_cast<uint64_t>(req.x) + static_cast<uint64_t>(req.width) > kMaxI32 ||
                static_cast<uint64_t>(req.y) + static_cast<uint64_t>(req.height) > kMaxI32 ||
                req.width > MAX_WIDTH || req.height > MAX_HEIGHT ||
                static_cast<uint64_t>(req.width) * static_cast<uint64_t>(req.height) > MAX_PIXELS) {
                if (!send_error(proto_out, req.request_id, Status::InvalidGeometry,
                                "viewport dimensions or coordinates exceed allowed bounds")) {
                    return 14;
                }
                maybe_shrink_warm_buf(pdf_buf);
                continue;
            }
        } else {
            if (req.x != 0 || req.y != 0 || req.width != 0 || req.height != 0) {
                if (!send_error(proto_out, req.request_id, Status::InvalidGeometry,
                                "full-page request must pass zero viewport coordinates")) {
                    return 14;
                }
                maybe_shrink_warm_buf(pdf_buf);
                continue;
            }
        }

        debug_cap.clear();

        // Keep pdf_buf immutable while doc and page are alive.
        std::unique_ptr<poppler::document> doc(
            poppler::document::load_from_raw_data(
                reinterpret_cast<const char *>(pdf_buf.data()),
                static_cast<int>(req.pdf_len)));
        if (!doc || doc->is_locked() || doc->pages() < 1) {
            std::string err = "failed to load single-page preview PDF";
            if (!debug_cap.msg.empty()) err += ": " + debug_cap.msg;
            if (!send_error(proto_out, req.request_id, Status::InvalidInput, err)) {
                return 14;
            }
            maybe_shrink_warm_buf(pdf_buf);
            continue;
        }

        std::unique_ptr<poppler::page> page(doc->create_page(0));
        if (!page) {
            page.reset();
            doc.reset();
            if (!send_error(proto_out, req.request_id, Status::RenderFailed,
                            "failed to open page 0")) {
                return 14;
            }
            maybe_shrink_warm_buf(pdf_buf);
            continue;
        }

        // Validate conservative page box bounds for viewport requests (prevents silent Poppler clamp).
        if (is_viewport) {
            const poppler::rectf box = page->page_rect(poppler::crop_box);
            const double bw = box.width();
            const double bh = box.height();
            const double max_px_w = std::floor(bw * static_cast<double>(req.dpi) / 72.0);
            const double max_px_h = std::floor(bh * static_cast<double>(req.dpi) / 72.0);
            if (!(std::isfinite(bw) && std::isfinite(bh) && bw > 0.0 && bh > 0.0) ||
                static_cast<double>(req.x) + static_cast<double>(req.width) > max_px_w ||
                static_cast<double>(req.y) + static_cast<double>(req.height) > max_px_h) {
                page.reset();
                doc.reset();
                if (!send_error(proto_out, req.request_id, Status::InvalidGeometry,
                                "viewport extends outside conservative page crop_box bounds")) {
                    return 14;
                }
                maybe_shrink_warm_buf(pdf_buf);
                continue;
            }
        }

        const int rx = is_viewport ? static_cast<int>(req.x) : -1;
        const int ry = is_viewport ? static_cast<int>(req.y) : -1;
        const int rw = is_viewport ? static_cast<int>(req.width) : -1;
        const int rh = is_viewport ? static_cast<int>(req.height) : -1;

        const double dpi_d = static_cast<double>(req.dpi);
        poppler::image image = renderer.render_page(
            page.get(), dpi_d, dpi_d, rx, ry, rw, rh, poppler::rotate_0);

        // Explicitly destroy page and doc before serialization/next request.
        page.reset();
        doc.reset();
        maybe_shrink_warm_buf(pdf_buf);

        if (!image.is_valid() || image.format() != poppler::image::format_rgb24 ||
            image.width() <= 0 || image.height() <= 0) {
            std::string err = "poppler render_page produced invalid image";
            if (!debug_cap.msg.empty()) err += ": " + debug_cap.msg;
            if (!send_error(proto_out, req.request_id, Status::RenderFailed, err)) {
                return 14;
            }
            continue;
        }

        const uint32_t out_w = static_cast<uint32_t>(image.width());
        const uint32_t out_h = static_cast<uint32_t>(image.height());
        if (is_viewport && (out_w != req.width || out_h != req.height)) {
            if (!send_error(proto_out, req.request_id, Status::RenderFailed,
                            "rendered viewport dimensions did not match request")) {
                return 14;
            }
            continue;
        }
        if (out_w > MAX_WIDTH || out_h > MAX_HEIGHT ||
            static_cast<uint64_t>(out_w) * static_cast<uint64_t>(out_h) > MAX_PIXELS ||
            image.bytes_per_row() < static_cast<int>(out_w * 3u)) {
            if (!send_error(proto_out, req.request_id, Status::RenderFailed,
                            "rendered image dimensions or stride exceed bounds")) {
                return 14;
            }
            continue;
        }

        convert_rgb24_to_rgba8888(image, rgba_buf);
        if (!send_rgba(proto_out, req.request_id, out_w, out_h, rgba_buf.data(), rgba_buf.size())) {
            return 15;
        }
        maybe_shrink_warm_buf(rgba_buf);
    }
}
