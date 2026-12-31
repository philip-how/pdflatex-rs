// Narrow regression test for the warm Poppler preview worker FreeType glyph cache.
//
// Compares a candidate worker executable against an uncached baseline worker
// executable (using the exact LRSQ/LRSR v1 binary protocol) across:
//   1. Repeated warm renders with visible text edits
//   2. Mutated embedded Type 1 font streams reusing the same PDF object ID / font name
//   3. Text-as-path rendering (stroked 1 Tr, fill+stroke 2 Tr, clip 7 Tr) after
//      warming the CBox/bitmap cache with normal filled 0 Tr text
//   4. Non-identity text transforms (rotation/skew/scale) and multiple DPIs / regions
//   5. LRU eviction stress (> 70 distinct embedded fonts > MAX_CACHED_FONTS=64)
//   6. Recoverable error handling interleaved with cached renders
//   7. Optional real PDF files passed as trailing command-line arguments
//
// Build & run:
//   g++ -std=c++20 -O2 -Wall -Wextra -Werror -Iscripts/preview-worker
//       scripts/preview-worker/regression_test.cpp -o /var/tmp/lrs-worker-regression
//   /var/tmp/lrs-worker-regression <baseline-worker> <candidate-worker> [extra.pdf ...]

#include "protocol.hpp"

#include <cerrno>
#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <fstream>
#include <sstream>
#include <string>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>
#include <vector>

namespace {

using namespace lrs_worker;

bool read_exact(int fd, uint8_t *buf, size_t len) {
    size_t off = 0;
    while (off < len) {
        ssize_t n = ::read(fd, buf + off, len - off);
        if (n > 0) {
            off += static_cast<size_t>(n);
            continue;
        }
        if (n < 0 && errno == EINTR) continue;
        return false;
    }
    return true;
}

bool write_exact(int fd, const uint8_t *buf, size_t len) {
    size_t off = 0;
    while (off < len) {
        ssize_t n = ::write(fd, buf + off, len - off);
        if (n > 0) {
            off += static_cast<size_t>(n);
            continue;
        }
        if (n < 0 && errno == EINTR) continue;
        return false;
    }
    return true;
}

struct WorkerResponse {
    uint16_t status = 0;
    uint32_t width  = 0;
    uint32_t height = 0;
    std::vector<uint8_t> payload;
};

class WorkerClient {
public:
    explicit WorkerClient(const char *path, bool advertise_compact = false,
                          bool advertise_gray_hint = false) {
        int in_pipe[2], out_pipe[2];
        if (::pipe2(in_pipe, O_CLOEXEC) != 0 || ::pipe2(out_pipe, O_CLOEXEC) != 0) {
            std::fprintf(stderr, "pipe2 failed\n");
            std::exit(1);
        }
        pid_ = ::fork();
        if (pid_ < 0) {
            std::fprintf(stderr, "fork failed\n");
            std::exit(1);
        }
        if (pid_ == 0) {
            ::dup2(in_pipe[0], STDIN_FILENO);
            ::dup2(out_pipe[1], STDOUT_FILENO);
            ::close(in_pipe[0]);
            ::close(in_pipe[1]);
            ::close(out_pipe[0]);
            ::close(out_pipe[1]);
            if (advertise_compact) {
                ::setenv(ENV_ADVERTISE_COMPACT_PIXELS, "1", 1);
            } else {
                ::unsetenv(ENV_ADVERTISE_COMPACT_PIXELS);
            }
            if (advertise_gray_hint) {
                ::setenv(ENV_ADVERTISE_GRAY_HINT, "1", 1);
            } else {
                ::unsetenv(ENV_ADVERTISE_GRAY_HINT);
            }
            ::execl(path, path, static_cast<char *>(nullptr));
            std::_Exit(127);
        }
        ::close(in_pipe[0]);
        ::close(out_pipe[1]);
        in_fd_  = in_pipe[1];
        out_fd_ = out_pipe[0];

        uint8_t hello[HELLO_HEADER_BYTES];
        if (!read_exact(out_fd_, hello, HELLO_HEADER_BYTES) ||
            std::memcmp(hello, HELLO_MAGIC, 4) != 0 ||
            get_u16_le(hello + 4) != PROTO_VERSION ||
            (get_u32_le(hello + 12) & HELLO_FLAG_CAN_RENDER) == 0) {
            std::fprintf(stderr, "handshake failed for %s\n", path);
            std::exit(1);
        }
        hello_flags_ = get_u32_le(hello + 12);
    }

    uint32_t hello_flags() const { return hello_flags_; }

    ~WorkerClient() {
        close_and_wait();
    }

    WorkerResponse request(const std::vector<uint8_t> &pdf, uint32_t dpi,
                           bool viewport, uint32_t x, uint32_t y, uint32_t w, uint32_t h,
                           bool compact = false, bool gray_hint = false) {
        uint8_t req[REQ_HEADER_BYTES];
        const uint32_t id = next_id_++;
        uint16_t flags = viewport ? REQ_FLAG_VIEWPORT : 0u;
        if (compact) flags |= REQ_FLAG_COMPACT_PIXELS;
        if (gray_hint) flags |= REQ_FLAG_GRAYSCALE_HINT;
        std::memcpy(req, REQ_MAGIC, 4);
        put_u16_le(req + 4, PROTO_VERSION);
        put_u16_le(req + 6, flags);
        put_u32_le(req + 8, id);
        put_u32_le(req + 12, dpi);
        put_u32_le(req + 16, viewport ? x : 0u);
        put_u32_le(req + 20, viewport ? y : 0u);
        put_u32_le(req + 24, viewport ? w : 0u);
        put_u32_le(req + 28, viewport ? h : 0u);
        put_u32_le(req + 32, static_cast<uint32_t>(pdf.size()));

        if (!write_exact(in_fd_, req, REQ_HEADER_BYTES) ||
            (!pdf.empty() && !write_exact(in_fd_, pdf.data(), pdf.size()))) {
            std::fprintf(stderr, "write request failed\n");
            std::exit(1);
        }

        uint8_t resp_hdr[RESP_HEADER_BYTES];
        if (!read_exact(out_fd_, resp_hdr, RESP_HEADER_BYTES) ||
            std::memcmp(resp_hdr, RESP_MAGIC, 4) != 0 ||
            get_u16_le(resp_hdr + 4) != PROTO_VERSION) {
            std::fprintf(stderr, "invalid response header\n");
            std::exit(1);
        }
        WorkerResponse r;
        r.status = get_u16_le(resp_hdr + 6);
        const uint32_t resp_id = get_u32_le(resp_hdr + 8);
        if (resp_id != id &&
            !(r.status == static_cast<uint16_t>(Status::InvalidProtocol) && resp_id == 0)) {
            std::fprintf(stderr, "unexpected response id %u (expected %u, status=%u)\n",
                         resp_id, id, r.status);
            std::exit(1);
        }
        r.width  = get_u32_le(resp_hdr + 12);
        r.height = get_u32_le(resp_hdr + 16);
        uint32_t plen = get_u32_le(resp_hdr + 20);
        r.payload.resize(plen);
        if (plen > 0 && !read_exact(out_fd_, r.payload.data(), plen)) {
            std::fprintf(stderr, "truncated response payload\n");
            std::exit(1);
        }
        return r;
    }

    int close_and_wait() {
        if (in_fd_ >= 0) {
            ::close(in_fd_);
            in_fd_ = -1;
        }
        if (out_fd_ >= 0) {
            ::close(out_fd_);
            out_fd_ = -1;
        }
        if (pid_ > 0) {
            int st = 0;
            ::waitpid(pid_, &st, 0);
            pid_ = -1;
            return (WIFEXITED(st) ? WEXITSTATUS(st) : -1);
        }
        return 0;
    }

private:
    pid_t pid_ = -1;
    int in_fd_ = -1;
    int out_fd_ = -1;
    uint32_t next_id_ = 1;
    uint32_t hello_flags_ = 0;
};

// Encode a Type 1 charstring integer.
void cs_num(std::vector<uint8_t> &cs, int v) {
    if (v >= -107 && v <= 107) {
        cs.push_back(static_cast<uint8_t>(v + 139));
    } else if (v >= 108 && v <= 1131) {
        int d = v - 108;
        cs.push_back(static_cast<uint8_t>((d / 256) + 247));
        cs.push_back(static_cast<uint8_t>(d % 256));
    } else if (v >= -1131 && v <= -108) {
        int d = -v - 108;
        cs.push_back(static_cast<uint8_t>((d / 256) + 251));
        cs.push_back(static_cast<uint8_t>(d % 256));
    } else {
        cs.push_back(255u);
        cs.push_back(static_cast<uint8_t>((v >> 24) & 0xff));
        cs.push_back(static_cast<uint8_t>((v >> 16) & 0xff));
        cs.push_back(static_cast<uint8_t>((v >> 8) & 0xff));
        cs.push_back(static_cast<uint8_t>(v & 0xff));
    }
}

// Build a simple Type 1 glyph charstring (lenIV = -1 -> unencrypted).
// shape_kind: 0 = filled rectangle, 1 = triangle, 2 = hollow-ish tall bar + variant height.
std::vector<uint8_t> make_glyph_cs(int shape_kind, int height_delta) {
    std::vector<uint8_t> cs;
    // hsbw: 50 700 hsbw (op 13)
    cs_num(cs, 50);
    cs_num(cs, 700);
    cs.push_back(13u);

    int h = 600 + (height_delta % 150);
    if (shape_kind == 0) {
        // Rectangle 550 x h
        cs_num(cs, 50); cs_num(cs, 50); cs.push_back(21u);   // rmoveto
        cs_num(cs, 550); cs.push_back(6u);                    // hlineto
        cs_num(cs, h);   cs.push_back(7u);                    // vlineto
        cs_num(cs, -550); cs.push_back(6u);                   // hlineto
        cs.push_back(9u);                                     // closepath
    } else if (shape_kind == 1) {
        // Triangle
        cs_num(cs, 50); cs_num(cs, 50); cs.push_back(21u);    // rmoveto
        cs_num(cs, 550); cs.push_back(6u);                    // hlineto
        cs_num(cs, -275); cs_num(cs, h); cs.push_back(5u);    // rlineto
        cs.push_back(9u);                                     // closepath
    } else {
        // Slanted parallelogram
        cs_num(cs, 100); cs_num(cs, 30); cs.push_back(21u);   // rmoveto
        cs_num(cs, 420); cs.push_back(6u);                    // hlineto
        cs_num(cs, 120); cs_num(cs, h); cs.push_back(5u);     // rlineto
        cs_num(cs, -420); cs.push_back(6u);                   // hlineto
        cs.push_back(9u);                                     // closepath
    }
    cs.push_back(14u);  // endchar
    return cs;
}

std::vector<uint8_t> make_notdef_cs() {
    std::vector<uint8_t> cs;
    cs_num(cs, 0);
    cs_num(cs, 500);
    cs.push_back(13u);  // hsbw
    cs.push_back(14u);  // endchar
    return cs;
}

// Adobe Type 1 eexec binary encryption (4-byte salt + plaintext).
std::vector<uint8_t> eexec_encrypt(const std::vector<uint8_t> &plain) {
    uint16_t r = 55665u;
    std::vector<uint8_t> out;
    out.reserve(plain.size() + 4);
    auto enc = [&](uint8_t b) {
        uint8_t c = static_cast<uint8_t>(b ^ (r >> 8));
        r = static_cast<uint16_t>((static_cast<uint32_t>(c) + r) * 52845u + 22719u);
        out.push_back(c);
    };
    enc(0x11); enc(0x22); enc(0x33); enc(0x44);
    for (uint8_t b : plain) enc(b);
    return out;
}

// Build a valid PFB-body Type 1 font stream (returning bytes + Length1/2/3).
struct Type1Stream {
    std::vector<uint8_t> bytes;
    size_t len1 = 0;
    size_t len2 = 0;
    size_t len3 = 0;
};

Type1Stream build_type1_font(int variant, int shape_a, int shape_b, int shape_c) {
    std::ostringstream hdr;
    hdr << "%!PS-AdobeFont-1.0: TestFont 1.0\n"
        << "% variant " << variant << "\n"
        << "11 dict begin\n"
        << "/FontInfo 2 dict dup begin\n"
        << "  /FullName (TestFont) readonly def\n"
        << "end readonly def\n"
        << "/FontName /TestFont def\n"
        << "/Encoding 256 array\n"
        << "0 1 255 {1 index exch /.notdef put} for\n"
        << "dup 65 /A put\n"
        << "dup 66 /B put\n"
        << "dup 67 /C put\n"
        << "readonly def\n"
        << "/PaintType 0 def\n"
        << "/FontType 1 def\n"
        << "/FontMatrix [0.001 0 0 0.001 0 0] readonly def\n"
        << "/FontBBox {0 0 1000 1000} readonly def\n"
        << "currentdict end\n"
        << "currentfile eexec\n";
    std::string part1 = hdr.str();

    std::vector<uint8_t> priv;
    auto append_str = [&](const std::string &s) {
        priv.insert(priv.end(), s.begin(), s.end());
    };
    auto append_cs = [&](const std::string &name, const std::vector<uint8_t> &cs) {
        append_str("/" + name + " " + std::to_string(cs.size()) + " RD ");
        priv.insert(priv.end(), cs.begin(), cs.end());
        append_str(" ND\n");
    };

    append_str("dup /Private 8 dict dup begin\n");
    append_str("/RD {string currentfile exch readstring pop} executeonly def\n");
    append_str("/ND {noaccess def} executeonly def\n");
    append_str("/NP {noaccess put} executeonly def\n");
    append_str("/BlueValues [] def\n");
    append_str("/lenIV -1 def\n");
    append_str("/MinFeature {16 16} def\n");
    append_str("/password 5839 def\n");
    append_str("2 index /CharStrings 4 dict dup begin\n");
    append_cs(".notdef", make_notdef_cs());
    append_cs("A", make_glyph_cs(shape_a, variant * 3));
    append_cs("B", make_glyph_cs(shape_b, variant * 5 + 20));
    append_cs("C", make_glyph_cs(shape_c, variant * 7 + 40));
    append_str("end\nend\nreadonly put\nnoaccess put\ndup /FontName get exch definefont pop\nmark currentfile closefile\n");

    std::vector<uint8_t> part2 = eexec_encrypt(priv);

    std::string part3;
    for (int i = 0; i < 8; ++i) part3 += "0000000000000000000000000000000000000000000000000000000000000000\n";
    part3 += "cleartomark\n";

    Type1Stream t1;
    t1.len1 = part1.size();
    t1.len2 = part2.size();
    t1.len3 = part3.size();
    t1.bytes.insert(t1.bytes.end(), part1.begin(), part1.end());
    t1.bytes.insert(t1.bytes.end(), part2.begin(), part2.end());
    t1.bytes.insert(t1.bytes.end(), part3.begin(), part3.end());
    return t1;
}

// Assemble a valid single-page PDF with embedded Type 1 font (obj 5 0 R) and custom content stream.
std::vector<uint8_t> build_one_page_pdf(const Type1Stream &t1, const std::string &content) {
    std::vector<uint8_t> pdf;
    auto push = [&](const std::string &s) {
        pdf.insert(pdf.end(), s.begin(), s.end());
    };

    std::vector<size_t> offsets(8, 0);
    push("%PDF-1.4\n");

    offsets[1] = pdf.size();
    push("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    offsets[2] = pdf.size();
    push("2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    offsets[3] = pdf.size();
    push("3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] "
         "/Resources << /Font << /F1 4 0 R >> >> /Contents 7 0 R >>\nendobj\n");

    offsets[4] = pdf.size();
    push("4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /TestFont "
         "/FirstChar 65 /LastChar 67 /Widths [700 700 700] /FontDescriptor 6 0 R >>\nendobj\n");

    offsets[5] = pdf.size();
    {
        std::ostringstream os;
        os << "5 0 obj\n<< /Length " << t1.bytes.size()
           << " /Length1 " << t1.len1
           << " /Length2 " << t1.len2
           << " /Length3 " << t1.len3 << " >>\nstream\n";
        push(os.str());
        pdf.insert(pdf.end(), t1.bytes.begin(), t1.bytes.end());
        push("\nendstream\nendobj\n");
    }

    offsets[6] = pdf.size();
    push("6 0 obj\n<< /Type /FontDescriptor /FontName /TestFont /Flags 32 "
         "/FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent 0 "
         "/CapHeight 700 /StemV 80 /FontFile 5 0 R >>\nendobj\n");

    offsets[7] = pdf.size();
    {
        std::ostringstream os;
        os << "7 0 obj\n<< /Length " << content.size() << " >>\nstream\n"
           << content << "\nendstream\nendobj\n";
        push(os.str());
    }

    size_t xref_off = pdf.size();
    push("xref\n0 8\n0000000000 65535 f \n");
    for (int i = 1; i <= 7; ++i) {
        char buf[32];
        std::snprintf(buf, sizeof(buf), "%010zu 00000 n \n", offsets[i]);
        push(buf);
    }
    std::ostringstream tr;
    tr << "trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n" << xref_off << "\n%%EOF\n";
    push(tr.str());
    return pdf;
}

void assert_same_response(const char *label, const WorkerResponse &a, const WorkerResponse &b,
                          uint16_t expected_status) {
    if (a.status != expected_status || b.status != expected_status) {
        std::fprintf(stderr, "FAIL [%s]: status baseline=%u candidate=%u expected=%u\n",
                     label, a.status, b.status, expected_status);
        std::exit(1);
    }
    if (a.width != b.width || a.height != b.height || a.payload != b.payload) {
        std::fprintf(stderr, "FAIL [%s]: output mismatch (%ux%u len=%zu vs %ux%u len=%zu)\n",
                     label, a.width, a.height, a.payload.size(), b.width, b.height, b.payload.size());
        std::exit(1);
    }
}

bool has_non_white_pixel(const std::vector<uint8_t> &rgba) {
    for (size_t i = 0; i + 3 < rgba.size(); i += 4) {
        if (rgba[i] != 255 || rgba[i + 1] != 255 || rgba[i + 2] != 255) return true;
    }
    return false;
}

}  // namespace

int main(int argc, char **argv) {
    if (argc < 3) {
        std::fprintf(stderr, "Usage: %s <baseline-worker> <candidate-worker> [extra.pdf ...]\n", argv[0]);
        return 2;
    }
    ::signal(SIGPIPE, SIG_IGN);

    WorkerClient base(argv[1]);
    WorkerClient cand(argv[2]);

    // 1. Repeated warm renders with visible edits (viewport + clipped-out glyphs)
    Type1Stream font_v1 = build_type1_font(1, 0, 1, 2);
    auto pdf_edit1 = build_one_page_pdf(
        font_v1,
        "BT /F1 36 Tf 30 350 Td (ABCAABBC) Tj 0 -150 Td (ABCABC) Tj 0 -150 Td (CCBBAA) Tj ET");
    auto pdf_edit2 = build_one_page_pdf(
        font_v1,
        "BT /F1 36 Tf 30 350 Td (ABCAABBC) Tj 0 -150 Td (CBACBA) Tj 0 -150 Td (CCBBAA) Tj ET");

    auto r1a = base.request(pdf_edit1, 150, true, 50, 200, 400, 300);
    auto r1b = cand.request(pdf_edit1, 150, true, 50, 200, 400, 300);
    assert_same_response("edit1_viewport", r1a, r1b, static_cast<uint16_t>(Status::Ok));
    if (!has_non_white_pixel(r1b.payload)) {
        std::fprintf(stderr, "FAIL [edit1_viewport]: rendered blank white image\n");
        return 1;
    }

    auto r2a = base.request(pdf_edit2, 150, true, 50, 200, 400, 300);
    auto r2b = cand.request(pdf_edit2, 150, true, 50, 200, 400, 300);
    assert_same_response("edit2_viewport", r2a, r2b, static_cast<uint16_t>(Status::Ok));
    if (r1b.payload == r2b.payload) {
        std::fprintf(stderr, "FAIL [edit2_viewport]: pixels did not change on visible edit\n");
        return 1;
    }

    // 2. Mutated embedded Type 1 font stream reusing identical PDF object ID / font name
    Type1Stream font_mut = build_type1_font(1, 1, 2, 0);  // Swapped glyph shapes!
    auto pdf_mut = build_one_page_pdf(
        font_mut,
        "BT /F1 36 Tf 30 350 Td (ABCAABBC) Tj 0 -150 Td (ABCABC) Tj 0 -150 Td (CCBBAA) Tj ET");
    auto r3a = base.request(pdf_mut, 150, true, 50, 200, 400, 300);
    auto r3b = cand.request(pdf_mut, 150, true, 50, 200, 400, 300);
    assert_same_response("mutated_font_same_objid", r3a, r3b, static_cast<uint16_t>(Status::Ok));
    if (r1b.payload == r3b.payload) {
        std::fprintf(stderr, "FAIL [mutated_font_same_objid]: stale glyph cache leaked!\n");
        return 1;
    }

    // 3. Text-as-path (stroked 1 Tr, fill+stroke 2 Tr, clip 7 Tr) AFTER warming with 0 Tr filled text
    auto pdf_warm_fill = build_one_page_pdf(
        font_v1,
        "BT /F1 48 Tf 0 Tr 40 200 Td (ABC) Tj ET");
    auto r4a = base.request(pdf_warm_fill, 150, false, 0, 0, 0, 0);
    auto r4b = cand.request(pdf_warm_fill, 150, false, 0, 0, 0, 0);
    assert_same_response("warm_fill_0Tr", r4a, r4b, static_cast<uint16_t>(Status::Ok));

    auto pdf_stroke_clip = build_one_page_pdf(
        font_v1,
        "q 2 w 1 0 0 RG BT /F1 48 Tf 1 Tr 40 260 Td (ABC) Tj ET Q "
        "q 2 w 0 0 1 RG 0 1 0 rg BT /F1 48 Tf 2 Tr 40 180 Td (ABC) Tj ET Q "
        "q BT /F1 48 Tf 7 Tr 40 100 Td (ABC) Tj ET 0.2 0.4 0.8 rg 30 90 300 80 re f Q");
    auto r5a = base.request(pdf_stroke_clip, 150, false, 0, 0, 0, 0);
    auto r5b = cand.request(pdf_stroke_clip, 150, false, 0, 0, 0, 0);
    assert_same_response("text_as_path_1Tr_2Tr_7Tr", r5a, r5b, static_cast<uint16_t>(Status::Ok));
    if (r4b.payload == r5b.payload) {
        std::fprintf(stderr, "FAIL [text_as_path]: expected different pixels from fill\n");
        return 1;
    }

    // 4. Rotated / skewed / scaled text transforms and multiple DPIs (72, 150, 300)
    auto pdf_xform = build_one_page_pdf(
        font_v1,
        "BT /F1 28 Tf 0.866 0.5 -0.5 0.866 80 120 Tm (ABC) Tj "
        "1 0.35 0 1.2 80 240 Tm (CBA) Tj ET");
    for (uint32_t dpi : {72u, 150u, 300u}) {
        auto rxa = base.request(pdf_xform, dpi, false, 0, 0, 0, 0);
        auto rxb = cand.request(pdf_xform, dpi, false, 0, 0, 0, 0);
        assert_same_response("rotated_scaled_dpi", rxa, rxb, static_cast<uint16_t>(Status::Ok));
    }

    // 5. Recoverable error handling interleaved with cached renders
    std::vector<uint8_t> bad_pdf{'n', 'o', 't', '-', 'p', 'd', 'f'};
    auto rea = base.request(bad_pdf, 150, false, 0, 0, 0, 0);
    auto reb = cand.request(bad_pdf, 150, false, 0, 0, 0, 0);
    assert_same_response("recoverable_bad_pdf", rea, reb, static_cast<uint16_t>(Status::InvalidInput));

    auto rga = base.request(pdf_edit1, 150, true, 5000, 5000, 100, 100);
    auto rgb = cand.request(pdf_edit1, 150, true, 5000, 5000, 100, 100);
    assert_same_response("recoverable_oob_viewport", rga, rgb, static_cast<uint16_t>(Status::InvalidGeometry));

    auto rrec_a = base.request(pdf_edit2, 150, true, 50, 200, 400, 300);
    auto rrec_b = cand.request(pdf_edit2, 150, true, 50, 200, 400, 300);
    assert_same_response("post_error_recovery", rrec_a, rrec_b, static_cast<uint16_t>(Status::Ok));

    // 6. LRU font eviction stress (> 72 distinct embedded font streams > MAX_CACHED_FONTS=64)
    std::vector<std::vector<uint8_t>> lru_pdfs;
    for (int v = 10; v < 82; ++v) {
        Type1Stream fv = build_type1_font(v, v % 3, (v + 1) % 3, (v + 2) % 3);
        auto pv = build_one_page_pdf(fv, "BT /F1 30 Tf 40 200 Td (ABCABC) Tj ET");
        auto ra = base.request(pv, 150, true, 50, 250, 300, 200);
        auto rb = cand.request(pv, 150, true, 50, 250, 300, 200);
        assert_same_response("lru_eviction_fill", ra, rb, static_cast<uint16_t>(Status::Ok));
        if (v == 10 || v == 40 || v == 81) lru_pdfs.push_back(std::move(pv));
    }
    for (size_t i = 0; i < lru_pdfs.size(); ++i) {
        auto ra = base.request(lru_pdfs[i], 150, true, 50, 250, 300, 200);
        auto rb = cand.request(lru_pdfs[i], 150, true, 50, 250, 300, 200);
        assert_same_response("lru_post_eviction_rerender", ra, rb, static_cast<uint16_t>(Status::Ok));
    }

    // 6b. Default v1 handshake compatibility (0x0001) + opted-in compact pixel
    //     protocol parity (Gray8 on monochrome, Rgb24 on color, odd & even widths).
    {
        if (base.hello_flags() != HELLO_FLAG_CAN_RENDER ||
            cand.hello_flags() != HELLO_FLAG_CAN_RENDER) {
            std::fprintf(stderr,
                         "FAIL: default v1 hello flags must be 0x%08x (base=0x%08x cand=0x%08x)\n",
                         HELLO_FLAG_CAN_RENDER, base.hello_flags(), cand.hello_flags());
            return 1;
        }

        // Direct old-client spawn without env opt-in must reject compact request flag.
        {
            WorkerClient cand_v1_strict(argv[2], /*advertise_compact=*/false);
            if (cand_v1_strict.hello_flags() != HELLO_FLAG_CAN_RENDER) {
                std::fprintf(stderr, "FAIL: strict v1 spawn advertised unexpected flags 0x%08x\n",
                             cand_v1_strict.hello_flags());
                return 1;
            }
            auto rejected = cand_v1_strict.request(pdf_edit1, 150, true, 50, 200, 399, 251, /*compact=*/true);
            if (rejected.status != static_cast<uint16_t>(Status::InvalidProtocol)) {
                std::fprintf(stderr, "FAIL: non-opted-in worker accepted compact request (status=%u)\n",
                             rejected.status);
                return 1;
            }
        }

        WorkerClient cand_compact(argv[2], /*advertise_compact=*/true);
        if (cand_compact.hello_flags() != (HELLO_FLAG_CAN_RENDER | HELLO_FLAG_COMPACT_PIXELS)) {
            std::fprintf(stderr, "FAIL: opted-in compact hello flags=0x%08x (expected 0x%08x)\n",
                         cand_compact.hello_flags(),
                         HELLO_FLAG_CAN_RENDER | HELLO_FLAG_COMPACT_PIXELS);
            return 1;
        }

        auto expand_compact_to_rgba = [](const WorkerResponse &r) -> std::vector<uint8_t> {
            const size_t pixels = static_cast<size_t>(r.width) * static_cast<size_t>(r.height);
            std::vector<uint8_t> out(pixels * 4u);
            if (r.status == static_cast<uint16_t>(Status::OkGray8)) {
                if (r.payload.size() != pixels) {
                    std::fprintf(stderr, "FAIL: OkGray8 payload size mismatch\n");
                    std::exit(1);
                }
                for (size_t i = 0; i < pixels; ++i) {
                    out[i * 4 + 0] = r.payload[i];
                    out[i * 4 + 1] = r.payload[i];
                    out[i * 4 + 2] = r.payload[i];
                    out[i * 4 + 3] = 255u;
                }
            } else if (r.status == static_cast<uint16_t>(Status::OkRgb24)) {
                if (r.payload.size() != pixels * 3u) {
                    std::fprintf(stderr, "FAIL: OkRgb24 payload size mismatch\n");
                    std::exit(1);
                }
                for (size_t i = 0; i < pixels; ++i) {
                    out[i * 4 + 0] = r.payload[i * 3 + 0];
                    out[i * 4 + 1] = r.payload[i * 3 + 1];
                    out[i * 4 + 2] = r.payload[i * 3 + 2];
                    out[i * 4 + 3] = 255u;
                }
            } else {
                std::fprintf(stderr, "FAIL: unexpected compact status %u\n", r.status);
                std::exit(1);
            }
            return out;
        };

        auto mono_ref = base.request(pdf_edit1, 150, true, 50, 200, 399, 251);
        auto mono_cmp = cand_compact.request(pdf_edit1, 150, true, 50, 200, 399, 251, /*compact=*/true);
        if (mono_cmp.status != static_cast<uint16_t>(Status::OkGray8) ||
            mono_cmp.width != mono_ref.width || mono_cmp.height != mono_ref.height ||
            expand_compact_to_rgba(mono_cmp) != mono_ref.payload) {
            std::fprintf(stderr, "FAIL: compact monochrome Gray8 parity mismatch\n");
            return 1;
        }

        auto pdf_color = build_one_page_pdf(
            font_v1, "0.8 0.1 0.2 rg 60 220 120 40 re f 0 0 0 rg BT /F1 32 Tf 40 200 Td (ABC) Tj ET");
        for (uint32_t vw : {399u, 400u}) {
            auto col_ref = base.request(pdf_color, 150, true, 50, 200, vw, 251);
            auto col_cmp = cand_compact.request(pdf_color, 150, true, 50, 200, vw, 251, /*compact=*/true);
            if (col_cmp.status != static_cast<uint16_t>(Status::OkRgb24) ||
                col_cmp.width != col_ref.width || col_cmp.height != col_ref.height ||
                expand_compact_to_rgba(col_cmp) != col_ref.payload) {
                std::fprintf(stderr, "FAIL: compact color Rgb24 parity mismatch (vw=%u)\n", vw);
                return 1;
            }
        }
        // Compact-only old-client spawn (ADVERTISE_COMPACT_PIXELS=1 without GRAY_HINT)
        // must advertise strictly 0x0003 and reject REQ_FLAG_GRAYSCALE_HINT.
        {
            WorkerClient cand_compact_only(argv[2], /*advertise_compact=*/true, /*advertise_gray_hint=*/false);
            if (cand_compact_only.hello_flags() != (HELLO_FLAG_CAN_RENDER | HELLO_FLAG_COMPACT_PIXELS)) {
                std::fprintf(stderr, "FAIL: compact-only spawn advertised unexpected flags 0x%08x\n",
                             cand_compact_only.hello_flags());
                return 1;
            }
            auto rejected = cand_compact_only.request(
                pdf_edit1, 150, true, 50, 200, 399, 251, /*compact=*/true, /*gray_hint=*/true);
            if (rejected.status != static_cast<uint16_t>(Status::InvalidProtocol)) {
                std::fprintf(stderr, "FAIL: compact-only worker accepted unadvertised gray_hint (status=%u)\n",
                             rejected.status);
                return 1;
            }
        }

        // Gray-hint + compact spawn (both opt-in env vars) advertises 0x0007 and renders
        // monochrome pages bit-for-bit identically to baseline RGB24 across odd & even widths.
        {
            WorkerClient cand_gray(argv[2], /*advertise_compact=*/true, /*advertise_gray_hint=*/true);
            if (cand_gray.hello_flags() != HELLO_KNOWN_FLAGS) {
                std::fprintf(stderr, "FAIL: gray+compact spawn hello flags=0x%08x (expected 0x%08x)\n",
                             cand_gray.hello_flags(), HELLO_KNOWN_FLAGS);
                return 1;
            }
            for (uint32_t vw : {399u, 400u}) {
                auto ref = base.request(pdf_edit1, 150, true, 50, 200, vw, 251);
                auto g8_cmp = cand_gray.request(pdf_edit1, 150, true, 50, 200, vw, 251, true, true);
                if (g8_cmp.status != static_cast<uint16_t>(Status::OkGray8) ||
                    g8_cmp.width != ref.width || g8_cmp.height != ref.height ||
                    expand_compact_to_rgba(g8_cmp) != ref.payload) {
                    std::fprintf(stderr, "FAIL: gray_hint compact parity mismatch (vw=%u)\n", vw);
                    return 1;
                }
                auto g8_rgba = cand_gray.request(pdf_edit1, 150, true, 50, 200, vw, 251, false, true);
                assert_same_response("gray_hint_rgba", ref, g8_rgba, static_cast<uint16_t>(Status::Ok));
            }
            // Full-page monochrome with gray_hint=true
            auto ref_full = base.request(pdf_edit1, 150, false, 0, 0, 0, 0);
            auto g8_full = cand_gray.request(pdf_edit1, 150, false, 0, 0, 0, 0, true, true);
            if (g8_full.status != static_cast<uint16_t>(Status::OkGray8) ||
                g8_full.width != ref_full.width || g8_full.height != ref_full.height ||
                expand_compact_to_rgba(g8_full) != ref_full.payload) {
                std::fprintf(stderr, "FAIL: gray_hint full-page parity mismatch\n");
                return 1;
            }
            // Color page with gray_hint=false still returns OkRgb24 matching baseline bit-for-bit.
            auto col_ref = base.request(pdf_color, 150, true, 50, 200, 399, 251);
            auto col_cmp = cand_gray.request(pdf_color, 150, true, 50, 200, 399, 251, true, false);
            if (col_cmp.status != static_cast<uint16_t>(Status::OkRgb24) ||
                expand_compact_to_rgba(col_cmp) != col_ref.payload) {
                std::fprintf(stderr, "FAIL: gray-capable worker color page parity mismatch\n");
                return 1;
            }
            // Streaming chunk-boundary and extreme odd/small widths (1x1, 1x257, 3x251,
            // 7x251, 513x300 spanning >64 KiB across Gray8, RGB24, RGB24->Gray8, and RGBA).
            struct EdgeGeom { uint32_t w; uint32_t h; };
            const EdgeGeom edge_geoms[] = {
                {1u, 1u}, {1u, 257u}, {3u, 251u}, {7u, 251u}, {513u, 300u}, {512u, 300u},
            };
            for (const auto &g : edge_geoms) {
                auto m_ref = base.request(pdf_edit1, 150, true, 50, 200, g.w, g.h);
                auto m_g8 = cand_gray.request(pdf_edit1, 150, true, 50, 200, g.w, g.h, true, true);
                if (m_g8.status != static_cast<uint16_t>(Status::OkGray8) ||
                    m_g8.width != m_ref.width || m_g8.height != m_ref.height ||
                    expand_compact_to_rgba(m_g8) != m_ref.payload) {
                    std::fprintf(stderr, "FAIL: streaming Gray8 parity mismatch (%ux%u)\n", g.w, g.h);
                    return 1;
                }
                auto m_r2g = cand_gray.request(pdf_edit1, 150, true, 50, 200, g.w, g.h, true, false);
                if (m_r2g.status != static_cast<uint16_t>(Status::OkGray8) ||
                    m_r2g.width != m_ref.width || m_r2g.height != m_ref.height ||
                    expand_compact_to_rgba(m_r2g) != m_ref.payload) {
                    std::fprintf(stderr, "FAIL: streaming RGB24->Gray8 parity mismatch (%ux%u)\n", g.w, g.h);
                    return 1;
                }
                auto m_g8_rgba = cand_gray.request(pdf_edit1, 150, true, 50, 200, g.w, g.h, false, true);
                assert_same_response("streaming_gray8_rgba", m_ref, m_g8_rgba, static_cast<uint16_t>(Status::Ok));
                auto m_rgb_rgba = cand_gray.request(pdf_edit1, 150, true, 50, 200, g.w, g.h, false, false);
                assert_same_response("streaming_rgb24_rgba", m_ref, m_rgb_rgba, static_cast<uint16_t>(Status::Ok));

                auto c_ref = base.request(pdf_color, 150, true, 50, 200, g.w, g.h);
                auto c_cmp = cand_gray.request(pdf_color, 150, true, 50, 200, g.w, g.h, true, false);
                if ((c_cmp.status != static_cast<uint16_t>(Status::OkRgb24) &&
                     c_cmp.status != static_cast<uint16_t>(Status::OkGray8)) ||
                    c_cmp.width != c_ref.width || c_cmp.height != c_ref.height ||
                    expand_compact_to_rgba(c_cmp) != c_ref.payload) {
                    std::fprintf(stderr, "FAIL: streaming color parity mismatch (%ux%u)\n", g.w, g.h);
                    return 1;
                }
            }
            // Oversized (>12 MiB RGB24) 600-DPI frame followed by ordinary 150-DPI frame.
            auto hi_ref = base.request(pdf_color, 600, false, 0, 0, 0, 0);
            auto hi_cmp = cand_gray.request(pdf_color, 600, false, 0, 0, 0, 0, true, false);
            if (hi_cmp.status != static_cast<uint16_t>(Status::OkRgb24) ||
                hi_cmp.width != hi_ref.width || hi_cmp.height != hi_ref.height ||
                expand_compact_to_rgba(hi_cmp) != hi_ref.payload) {
                std::fprintf(stderr, "FAIL: oversized 600-DPI streaming parity mismatch\n");
                return 1;
            }
            auto post_hi_ref = base.request(pdf_edit2, 150, false, 0, 0, 0, 0);
            auto post_hi_cmp = cand_gray.request(pdf_edit2, 150, false, 0, 0, 0, 0, true, true);
            if (post_hi_cmp.status != static_cast<uint16_t>(Status::OkGray8) ||
                expand_compact_to_rgba(post_hi_cmp) != post_hi_ref.payload) {
                std::fprintf(stderr, "FAIL: post-oversized 150-DPI parity mismatch\n");
                return 1;
            }
            int rc_gray = cand_gray.close_and_wait();
            if (rc_gray != 0) {
                std::fprintf(stderr, "FAIL: gray+compact worker clean EOF exit code=%d\n", rc_gray);
                return 1;
            }
        }

        int rc_compact = cand_compact.close_and_wait();
        if (rc_compact != 0) {
            std::fprintf(stderr, "FAIL: compact worker clean EOF exit code=%d\n", rc_compact);
            return 1;
        }
    }

    // 7. Optional real PDFs passed on CLI (render twice each: cold + warm, viewport + full-page)
    for (int i = 3; i < argc; ++i) {
        std::ifstream ifs(argv[i], std::ios::binary);
        if (!ifs) {
            std::fprintf(stderr, "FAIL: cannot open %s\n", argv[i]);
            return 1;
        }
        std::vector<uint8_t> pdf((std::istreambuf_iterator<char>(ifs)),
                                 std::istreambuf_iterator<char>());
        for (int pass = 0; pass < 2; ++pass) {
            auto rva = base.request(pdf, 150, true, 150, 700, 900, 600);
            auto rvb = cand.request(pdf, 150, true, 150, 700, 900, 600);
            assert_same_response(argv[i], rva, rvb, static_cast<uint16_t>(Status::Ok));
        }
        auto rfa = base.request(pdf, 150, false, 0, 0, 0, 0);
        auto rfb = cand.request(pdf, 150, false, 0, 0, 0, 0);
        assert_same_response("real_pdf_fullpage", rfa, rfb, static_cast<uint16_t>(Status::Ok));
    }

    int rc_base = base.close_and_wait();
    int rc_cand = cand.close_and_wait();
    if (rc_base != 0 || rc_cand != 0) {
        std::fprintf(stderr, "FAIL: clean EOF shutdown exit codes base=%d cand=%d\n", rc_base, rc_cand);
        return 1;
    }

    std::printf("PASS: all FreeType glyph-cache regression checks matched baseline bit-for-bit (extra_pdfs=%d)\n",
                argc - 3);
    return 0;
}
