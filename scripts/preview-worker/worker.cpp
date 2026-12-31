#include "protocol.hpp"

#include <poppler-document.h>
#include <poppler-global.h>
#include <poppler-image.h>
#include <poppler-page-renderer.h>
#include <poppler-page.h>
#include <poppler-rectangle.h>
#include <poppler-version.h>

#include <algorithm>
#include <cerrno>
#include <cmath>
#include <csignal>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <dlfcn.h>
#include <fcntl.h>
#include <limits>
#include <memory>
#include <string>
#include <sys/uio.h>
#include <unistd.h>
#include <unordered_map>
#include <unordered_set>
#include <vector>

#if defined(__linux__) && defined(__x86_64__)

// ---------------------------------------------------------------------------
// Bounded, exact-byte content-keyed FreeType 2 glyph CBox and bitmap cache.
//
// Poppler's poppler::page_renderer::render_page creates and destroys a fresh
// SplashOutputDev / SplashFontEngine / FT_Library on every request, and
// SplashFTFont::makeGlyph calls FT_Load_Glyph before viewport clip testing
// without caching clipped-out glyphs. Interposing the narrow set of FreeType
// C ABI entry points used by SplashFTFont lets the warm worker reuse exact
// FreeType CBox and rendered bitmap results both within a page and across
// warm edits while preserving bit-for-bit identical Splash pixels.
// ---------------------------------------------------------------------------
extern "C" {

typedef signed long    FT_Long;
typedef unsigned long  FT_ULong;
typedef signed int     FT_Int;
typedef unsigned int   FT_UInt;
typedef signed short   FT_Short;
typedef unsigned short FT_UShort;
typedef int            FT_Error;
typedef signed long    FT_Pos;
typedef signed long    FT_Fixed;
typedef signed long    FT_F26Dot6;
typedef unsigned char  FT_Byte;

struct FT_LibraryRec_;
typedef FT_LibraryRec_ *FT_Library;

struct FT_Generic {
    void *data;
    void (*finalizer)(void *object);
};

struct FT_BBox {
    FT_Pos xMin, yMin;
    FT_Pos xMax, yMax;
};

struct FT_Vector {
    FT_Pos x;
    FT_Pos y;
};

struct FT_Matrix {
    FT_Fixed xx, xy;
    FT_Fixed yx, yy;
};

struct FT_Bitmap {
    unsigned int   rows;
    unsigned int   width;
    int            pitch;
    unsigned char *buffer;
    unsigned short num_grays;
    unsigned char  pixel_mode;
    unsigned char  palette_mode;
    void          *palette;
};

struct FT_Outline {
    unsigned short  n_contours;
    unsigned short  n_points;
    FT_Vector      *points;
    unsigned char  *tags;
    unsigned short *contours;
    int             flags;
};

struct FT_Glyph_Metrics {
    FT_Pos width;
    FT_Pos height;
    FT_Pos horiBearingX;
    FT_Pos horiBearingY;
    FT_Pos horiAdvance;
    FT_Pos vertBearingX;
    FT_Pos vertBearingY;
    FT_Pos vertAdvance;
};

struct FT_FaceRec_;
struct FT_GlyphSlotRec_ {
    FT_Library        library;
    FT_FaceRec_      *face;
    FT_GlyphSlotRec_ *next;
    FT_UInt           glyph_index;
    FT_Generic        generic;
    FT_Glyph_Metrics  metrics;
    FT_Fixed          linearHoriAdvance;
    FT_Fixed          linearVertAdvance;
    FT_Vector         advance;
    unsigned int      format;
    FT_Bitmap         bitmap;
    FT_Int            bitmap_left;
    FT_Int            bitmap_top;
    FT_Outline        outline;
};
typedef FT_GlyphSlotRec_ *FT_GlyphSlot;

struct FT_Size_Metrics {
    FT_UShort x_ppem;
    FT_UShort y_ppem;
    FT_Fixed  x_scale;
    FT_Fixed  y_scale;
    FT_Pos    ascender;
    FT_Pos    descender;
    FT_Pos    height;
    FT_Pos    max_advance;
};

struct FT_SizeRec_ {
    FT_FaceRec_    *face;
    FT_Generic      generic;
    FT_Size_Metrics metrics;
    void           *internal;
};
typedef FT_SizeRec_ *FT_Size;

struct FT_FaceRec_ {
    FT_Long      num_faces;
    FT_Long      face_index;
    FT_Long      face_flags;
    FT_Long      style_flags;
    FT_Long      num_glyphs;
    const char  *family_name;
    const char  *style_name;
    FT_Int       num_fixed_sizes;
    void        *available_sizes;
    FT_Int       num_charmaps;
    void        *charmaps;
    FT_Generic   generic;
    FT_BBox      bbox;
    FT_UShort    units_per_EM;
    FT_Short     ascender;
    FT_Short     descender;
    FT_Short     height;
    FT_Short     max_advance_width;
    FT_Short     max_advance_height;
    FT_Short     underline_position;
    FT_Short     underline_thickness;
    FT_GlyphSlot glyph;
    FT_Size      size;
};
typedef FT_FaceRec_ *FT_Face;

}  // extern "C"

static_assert(offsetof(FT_FaceRec_, face_flags) == 0x10, "FT_FaceRec::face_flags offset");
static_assert(offsetof(FT_FaceRec_, glyph) == 0x98, "FT_FaceRec::glyph offset");
static_assert(offsetof(FT_FaceRec_, size) == 0xa0, "FT_FaceRec::size offset");
static_assert(offsetof(FT_GlyphSlotRec_, bitmap) == 0x98, "FT_GlyphSlot::bitmap offset");
static_assert(offsetof(FT_GlyphSlotRec_, bitmap_left) == 0xc0, "FT_GlyphSlot::bitmap_left offset");
static_assert(offsetof(FT_GlyphSlotRec_, bitmap_top) == 0xc4, "FT_GlyphSlot::bitmap_top offset");
static_assert(offsetof(FT_GlyphSlotRec_, outline) == 0xc8, "FT_GlyphSlot::outline offset");
static_assert(offsetof(FT_SizeRec_, metrics) == 0x18, "FT_SizeRec::metrics offset");

namespace ft_cache {

constexpr FT_Long FT_FACE_FLAG_MULTIPLE_MASTERS = 1L << 8;
constexpr int32_t POPPLER_SPLASH_AA_LOAD_FLAGS  = 0x0a;  // FT_LOAD_NO_HINTING | FT_LOAD_NO_BITMAP

// Hard worker-local cache memory and entry bounds.
constexpr size_t MAX_SINGLE_FONT_BYTES   = 2u * 1024u * 1024u;
constexpr size_t MAX_TOTAL_FONT_BYTES    = 8u * 1024u * 1024u;
constexpr size_t MAX_CACHED_FONTS        = 64u;
constexpr size_t MAX_CBOX_ENTRIES        = 16384u;
constexpr size_t MAX_BITMAP_ENTRIES      = 8192u;
constexpr size_t MAX_TOTAL_BITMAP_BYTES  = 8u * 1024u * 1024u;
constexpr size_t MAX_SINGLE_BITMAP_BYTES = 256u * 1024u;

using FnInitFreeType     = FT_Error (*)(FT_Library *);
using FnLibraryVersion   = void (*)(FT_Library, FT_Int *, FT_Int *, FT_Int *);
using FnNewMemoryFace    = FT_Error (*)(FT_Library, const FT_Byte *, FT_Long, FT_Long, FT_Face *);
using FnDoneFace         = FT_Error (*)(FT_Face);
using FnDoneFreeType     = FT_Error (*)(FT_Library);
using FnSetTransform     = void (*)(FT_Face, FT_Matrix *, FT_Vector *);
using FnLoadGlyph        = FT_Error (*)(FT_Face, FT_UInt, int32_t);
using FnOutlineGetCBox   = void (*)(const FT_Outline *, FT_BBox *);
using FnRenderGlyph      = FT_Error (*)(FT_GlyphSlot, int32_t);
using FnGetGlyph         = FT_Error (*)(FT_GlyphSlot, void *);
using FnOutlineDecompose = FT_Error (*)(FT_Outline *, const void *, void *);
using FnOutlineCheck     = FT_Error (*)(FT_Outline *);
using FnSetCharSize      = FT_Error (*)(FT_Face, FT_F26Dot6, FT_F26Dot6, FT_UInt, FT_UInt);
using FnSetPixelSizes    = FT_Error (*)(FT_Face, FT_UInt, FT_UInt);

struct RealFT {
    FnInitFreeType     init_freetype     = nullptr;
    FnLibraryVersion   library_version   = nullptr;
    FnNewMemoryFace    new_memory_face   = nullptr;
    FnDoneFace         done_face         = nullptr;
    FnDoneFreeType     done_freetype     = nullptr;
    FnSetTransform     set_transform     = nullptr;
    FnLoadGlyph        load_glyph        = nullptr;
    FnOutlineGetCBox   outline_get_cbox  = nullptr;
    FnRenderGlyph      render_glyph      = nullptr;
    FnGetGlyph         get_glyph         = nullptr;
    FnOutlineDecompose outline_decompose = nullptr;
    FnOutlineCheck     outline_check     = nullptr;
    FnSetCharSize      set_char_size     = nullptr;
    FnSetPixelSizes    set_pixel_sizes   = nullptr;
    bool initialized = false;
    bool resolved    = false;

    void init() {
        if (initialized) return;
        initialized = true;
        init_freetype     = reinterpret_cast<FnInitFreeType>(::dlsym(RTLD_NEXT, "FT_Init_FreeType"));
        library_version   = reinterpret_cast<FnLibraryVersion>(::dlsym(RTLD_NEXT, "FT_Library_Version"));
        new_memory_face   = reinterpret_cast<FnNewMemoryFace>(::dlsym(RTLD_NEXT, "FT_New_Memory_Face"));
        done_face         = reinterpret_cast<FnDoneFace>(::dlsym(RTLD_NEXT, "FT_Done_Face"));
        done_freetype     = reinterpret_cast<FnDoneFreeType>(::dlsym(RTLD_NEXT, "FT_Done_FreeType"));
        set_transform     = reinterpret_cast<FnSetTransform>(::dlsym(RTLD_NEXT, "FT_Set_Transform"));
        load_glyph        = reinterpret_cast<FnLoadGlyph>(::dlsym(RTLD_NEXT, "FT_Load_Glyph"));
        outline_get_cbox  = reinterpret_cast<FnOutlineGetCBox>(::dlsym(RTLD_NEXT, "FT_Outline_Get_CBox"));
        render_glyph      = reinterpret_cast<FnRenderGlyph>(::dlsym(RTLD_NEXT, "FT_Render_Glyph"));
        get_glyph         = reinterpret_cast<FnGetGlyph>(::dlsym(RTLD_NEXT, "FT_Get_Glyph"));
        outline_decompose = reinterpret_cast<FnOutlineDecompose>(::dlsym(RTLD_NEXT, "FT_Outline_Decompose"));
        outline_check     = reinterpret_cast<FnOutlineCheck>(::dlsym(RTLD_NEXT, "FT_Outline_Check"));
        set_char_size     = reinterpret_cast<FnSetCharSize>(::dlsym(RTLD_NEXT, "FT_Set_Char_Size"));
        set_pixel_sizes   = reinterpret_cast<FnSetPixelSizes>(::dlsym(RTLD_NEXT, "FT_Set_Pixel_Sizes"));
        resolved = init_freetype && library_version && new_memory_face && done_face &&
                   done_freetype && set_transform && load_glyph && outline_get_cbox &&
                   render_glyph && get_glyph && outline_decompose && outline_check &&
                   set_char_size && set_pixel_sizes;
    }
};

static RealFT g_ft;
static bool g_in_hook      = false;
static bool g_cache_active = false;

struct HookGuard {
    HookGuard() { g_in_hook = true; }
    ~HookGuard() { g_in_hook = false; }
};

inline uint64_t hash_bytes(const uint8_t *data, size_t len, uint64_t seed) {
    uint64_t h = 14695981039346656037ull ^ seed;
    size_t i = 0;
    for (; i + 8 <= len; i += 8) {
        uint64_t v;
        std::memcpy(&v, data + i, 8);
        h ^= v;
        h *= 1099511628211ull;
    }
    for (; i < len; ++i) {
        h ^= data[i];
        h *= 1099511628211ull;
    }
    h ^= h >> 33;
    h *= 0xff51afd7ed558ccdull;
    h ^= h >> 33;
    return h;
}

struct CachedFont {
    uint32_t id         = 0;
    FT_Long  face_index = 0;
    uint64_t hash       = 0;
    uint64_t last_used  = 0;
    std::vector<uint8_t> bytes;
};

struct GlyphKey {
    uint32_t font_id;
    FT_UInt  glyph_index;
    int32_t  load_flags;
    uint16_t x_ppem;
    uint16_t y_ppem;
    FT_Fixed x_scale;
    FT_Fixed y_scale;
    FT_Fixed m_xx;
    FT_Fixed m_xy;
    FT_Fixed m_yx;
    FT_Fixed m_yy;
    FT_Pos   delta_x;
    FT_Pos   delta_y;

    bool operator==(const GlyphKey &o) const {
        return font_id == o.font_id &&
               glyph_index == o.glyph_index &&
               load_flags == o.load_flags &&
               x_ppem == o.x_ppem &&
               y_ppem == o.y_ppem &&
               x_scale == o.x_scale &&
               y_scale == o.y_scale &&
               m_xx == o.m_xx && m_xy == o.m_xy &&
               m_yx == o.m_yx && m_yy == o.m_yy &&
               delta_x == o.delta_x && delta_y == o.delta_y;
    }
};

struct GlyphKeyHash {
    size_t operator()(const GlyphKey &k) const noexcept {
        uint64_t h = 0x9e3779b97f4a7c15ull;
        auto mix = [&](uint64_t v) {
            h ^= v + 0x9e3779b97f4a7c15ull + (h << 6) + (h >> 2);
        };
        mix((static_cast<uint64_t>(k.font_id) << 32) | k.glyph_index);
        mix((static_cast<uint64_t>(static_cast<uint32_t>(k.load_flags)) << 32) |
            (static_cast<uint64_t>(k.x_ppem) << 16) | k.y_ppem);
        mix(static_cast<uint64_t>(k.x_scale));
        mix(static_cast<uint64_t>(k.y_scale));
        mix(static_cast<uint64_t>(k.m_xx));
        mix(static_cast<uint64_t>(k.m_xy));
        mix(static_cast<uint64_t>(k.m_yx));
        mix(static_cast<uint64_t>(k.m_yy));
        mix(static_cast<uint64_t>(k.delta_x));
        mix(static_cast<uint64_t>(k.delta_y));
        return static_cast<size_t>(h);
    }
};

struct BitmapKey {
    GlyphKey gk;
    int32_t  render_mode;

    bool operator==(const BitmapKey &o) const {
        return render_mode == o.render_mode && gk == o.gk;
    }
};

struct BitmapKeyHash {
    size_t operator()(const BitmapKey &k) const noexcept {
        size_t h = GlyphKeyHash{}(k.gk);
        return h ^ (static_cast<size_t>(k.render_mode) * 0x9e3779b97f4a7c15ull + (h << 6) + (h >> 2));
    }
};

struct CachedBitmap {
    unsigned int   rows         = 0;
    unsigned int   width        = 0;
    int            pitch        = 0;
    unsigned short num_grays    = 0;
    unsigned char  pixel_mode   = 0;
    unsigned char  palette_mode = 0;
    FT_Int         bitmap_left  = 0;
    FT_Int         bitmap_top   = 0;
    std::vector<uint8_t> pixels;
};

struct ActiveFace {
    uint32_t   font_id       = 0;
    FT_Library library       = nullptr;
    bool       has_transform = false;
    FT_Matrix  matrix{0x10000L, 0, 0, 0x10000L};
    FT_Vector  delta{0, 0};

    // Deferred glyph-load state for face->glyph.
    bool      has_pending  = false;
    bool      materialized = true;
    GlyphKey  pending_key{};
    FT_BBox   pending_cbox{};

    // Original FreeType bitmap saved while slot->bitmap.buffer points into bitmap_cache.
    bool      bitmap_swapped = false;
    FT_Bitmap saved_bitmap{};
    FT_Int    saved_left = 0;
    FT_Int    saved_top  = 0;
};

struct CacheState {
    uint32_t next_font_id = 1;
    uint64_t use_clock    = 0;
    std::vector<CachedFont> fonts;
    size_t total_font_bytes = 0;

    std::unordered_map<GlyphKey, FT_BBox, GlyphKeyHash> cbox_cache;
    std::unordered_map<BitmapKey, CachedBitmap, BitmapKeyHash> bitmap_cache;
    size_t total_bitmap_bytes = 0;

    std::unordered_map<FT_Face, ActiveFace> active_faces;
    std::unordered_map<FT_GlyphSlot, FT_Face> slot_to_face;
    std::unordered_map<const FT_Outline *, FT_Face> outline_to_face;

    void restore_bitmap(FT_Face face, ActiveFace &af) {
        if (af.bitmap_swapped && face && face->glyph) {
            face->glyph->bitmap      = af.saved_bitmap;
            face->glyph->bitmap_left = af.saved_left;
            face->glyph->bitmap_top  = af.saved_top;
            af.bitmap_swapped        = false;
        }
    }

    void restore_all_swapped() {
        for (auto &kv : active_faces) {
            restore_bitmap(kv.first, kv.second);
        }
    }

    void clear_all_caches() {
        restore_all_swapped();
        fonts.clear();
        total_font_bytes = 0;
        cbox_cache.clear();
        bitmap_cache.clear();
        total_bitmap_bytes = 0;
        for (auto &kv : active_faces) {
            kv.second.font_id     = 0;
            kv.second.has_pending = false;
        }
    }

    void evict_lru_fonts_for(size_t needed_bytes) {
        std::unordered_set<uint32_t> pinned;
        for (const auto &kv : active_faces) {
            if (kv.second.font_id != 0) pinned.insert(kv.second.font_id);
        }

        std::unordered_set<uint32_t> evicted;
        while (fonts.size() >= MAX_CACHED_FONTS ||
               total_font_bytes + needed_bytes > MAX_TOTAL_FONT_BYTES) {
            size_t victim = fonts.size();
            uint64_t oldest = std::numeric_limits<uint64_t>::max();
            for (size_t i = 0; i < fonts.size(); ++i) {
                if (pinned.count(fonts[i].id) != 0) continue;
                if (fonts[i].last_used < oldest) {
                    oldest = fonts[i].last_used;
                    victim = i;
                }
            }
            if (victim == fonts.size()) break;
            evicted.insert(fonts[victim].id);
            total_font_bytes -= fonts[victim].bytes.size();
            fonts.erase(fonts.begin() + static_cast<std::ptrdiff_t>(victim));
        }

        if (!evicted.empty()) {
            restore_all_swapped();
            for (auto it = cbox_cache.begin(); it != cbox_cache.end(); ) {
                if (evicted.count(it->first.font_id) != 0) {
                    it = cbox_cache.erase(it);
                } else {
                    ++it;
                }
            }
            for (auto it = bitmap_cache.begin(); it != bitmap_cache.end(); ) {
                if (evicted.count(it->first.gk.font_id) != 0) {
                    total_bitmap_bytes -= it->second.pixels.size();
                    it = bitmap_cache.erase(it);
                } else {
                    ++it;
                }
            }
        }
    }

    uint32_t intern_font(const FT_Byte *data, FT_Long len, FT_Long face_index) {
        if (!data || len <= 0 || static_cast<size_t>(len) > MAX_SINGLE_FONT_BYTES) return 0;
        const size_t ulen = static_cast<size_t>(len);
        const uint64_t h = hash_bytes(
            data, ulen,
            static_cast<uint64_t>(face_index) ^ (ulen * 0x9e3779b97f4a7c15ull));

        for (auto &f : fonts) {
            if (f.hash == h && f.face_index == face_index &&
                f.bytes.size() == ulen &&
                std::memcmp(f.bytes.data(), data, ulen) == 0) {
                f.last_used = ++use_clock;
                return f.id;
            }
        }

        if (fonts.size() >= MAX_CACHED_FONTS ||
            total_font_bytes + ulen > MAX_TOTAL_FONT_BYTES) {
            evict_lru_fonts_for(ulen);
        }
        if (fonts.size() >= MAX_CACHED_FONTS ||
            total_font_bytes + ulen > MAX_TOTAL_FONT_BYTES) {
            return 0;
        }

        if (next_font_id == 0) {
            clear_all_caches();
            next_font_id = 1;
        }
        CachedFont cf;
        cf.id         = next_font_id++;
        cf.face_index = face_index;
        cf.hash       = h;
        cf.last_used  = ++use_clock;
        cf.bytes.assign(data, data + ulen);
        total_font_bytes += ulen;
        fonts.push_back(std::move(cf));
        return fonts.back().id;
    }

    FT_Error materialize(FT_Face face, ActiveFace &af) {
        restore_bitmap(face, af);
        if (!af.has_pending || af.materialized) return 0;
        af.materialized = true;
        HookGuard guard;
        return g_ft.load_glyph(face, af.pending_key.glyph_index, af.pending_key.load_flags);
    }

    void detach_face(FT_Face face) {
        auto it = active_faces.find(face);
        if (it == active_faces.end()) return;
        restore_bitmap(face, it->second);
        if (face && face->glyph) {
            slot_to_face.erase(face->glyph);
            outline_to_face.erase(&face->glyph->outline);
        }
        active_faces.erase(it);
    }

    void restore_all_for_library(FT_Library lib) {
        for (auto it = active_faces.begin(); it != active_faces.end(); ) {
            if (it->second.library == lib) {
                FT_Face f = it->first;
                restore_bitmap(f, it->second);
                if (f && f->glyph) {
                    slot_to_face.erase(f->glyph);
                    outline_to_face.erase(&f->glyph->outline);
                }
                it = active_faces.erase(it);
            } else {
                ++it;
            }
        }
    }
};

static CacheState g_state;

void init_and_verify() {
    g_ft.init();
    if (!g_ft.resolved) return;

    FT_Library probe_lib = nullptr;
    FT_Error err = 0;
    FT_Int ft_major = 0;
    FT_Int ft_minor = 0;
    FT_Int ft_patch = 0;
    {
        HookGuard guard;
        err = g_ft.init_freetype(&probe_lib);
        if (err == 0 && probe_lib) {
            g_ft.library_version(probe_lib, &ft_major, &ft_minor, &ft_patch);
            g_ft.done_freetype(probe_lib);
        }
    }
    if (err != 0 || ft_major != 2) return;

    g_state.cbox_cache.reserve(4096);
    g_state.bitmap_cache.reserve(4096);
    g_cache_active = true;
}

void finish_request() {
    if (!g_cache_active) return;
    g_state.restore_all_swapped();
}

}  // namespace ft_cache

extern "C" {

FT_Error FT_New_Memory_Face(FT_Library library, const FT_Byte *file_base,
                            FT_Long file_size, FT_Long face_index, FT_Face *aface) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.new_memory_face) return -1;
    if (ft_cache::g_in_hook || !ft_cache::g_cache_active) {
        return ft_cache::g_ft.new_memory_face(library, file_base, file_size, face_index, aface);
    }
    FT_Error err;
    {
        ft_cache::HookGuard guard;
        err = ft_cache::g_ft.new_memory_face(library, file_base, file_size, face_index, aface);
    }
    if (err == 0 && aface && *aface && face_index >= 0) {
        FT_Face face = *aface;
        ft_cache::g_state.detach_face(face);
        if ((face->face_flags & ft_cache::FT_FACE_FLAG_MULTIPLE_MASTERS) == 0 && face->glyph) {
            uint32_t fid = ft_cache::g_state.intern_font(file_base, file_size, face_index);
            if (fid != 0) {
                ft_cache::ActiveFace af;
                af.font_id = fid;
                af.library = library;
                ft_cache::g_state.active_faces[face]         = af;
                ft_cache::g_state.slot_to_face[face->glyph]  = face;
                ft_cache::g_state.outline_to_face[&face->glyph->outline] = face;
            }
        }
    }
    return err;
}

FT_Error FT_Done_Face(FT_Face face) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.done_face) return -1;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && face) {
        ft_cache::g_state.detach_face(face);
    }
    ft_cache::HookGuard guard;
    return ft_cache::g_ft.done_face(face);
}

FT_Error FT_Done_FreeType(FT_Library library) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.done_freetype) return -1;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && library) {
        ft_cache::g_state.restore_all_for_library(library);
    }
    ft_cache::HookGuard guard;
    return ft_cache::g_ft.done_freetype(library);
}

void FT_Set_Transform(FT_Face face, FT_Matrix *matrix, FT_Vector *delta) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.set_transform) return;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && face) {
        auto it = ft_cache::g_state.active_faces.find(face);
        if (it != ft_cache::g_state.active_faces.end()) {
            ft_cache::g_state.restore_bitmap(face, it->second);
            it->second.has_transform = true;
            if (matrix) {
                it->second.matrix = *matrix;
            } else {
                it->second.matrix = FT_Matrix{0x10000L, 0, 0, 0x10000L};
            }
            if (delta) {
                it->second.delta = *delta;
            } else {
                it->second.delta = FT_Vector{0, 0};
            }
            it->second.has_pending = false;
        }
    }
    ft_cache::HookGuard guard;
    ft_cache::g_ft.set_transform(face, matrix, delta);
}

FT_Error FT_Set_Char_Size(FT_Face face, FT_F26Dot6 cw, FT_F26Dot6 ch, FT_UInt hres, FT_UInt vres) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.set_char_size) return -1;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && face) {
        auto it = ft_cache::g_state.active_faces.find(face);
        if (it != ft_cache::g_state.active_faces.end()) {
            ft_cache::g_state.restore_bitmap(face, it->second);
            it->second.has_pending = false;
        }
    }
    ft_cache::HookGuard guard;
    return ft_cache::g_ft.set_char_size(face, cw, ch, hres, vres);
}

FT_Error FT_Set_Pixel_Sizes(FT_Face face, FT_UInt pw, FT_UInt ph) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.set_pixel_sizes) return -1;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && face) {
        auto it = ft_cache::g_state.active_faces.find(face);
        if (it != ft_cache::g_state.active_faces.end()) {
            ft_cache::g_state.restore_bitmap(face, it->second);
            it->second.has_pending = false;
        }
    }
    ft_cache::HookGuard guard;
    return ft_cache::g_ft.set_pixel_sizes(face, pw, ph);
}

FT_Error FT_Load_Glyph(FT_Face face, FT_UInt glyph_index, int32_t load_flags) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.load_glyph) return -1;
    if (ft_cache::g_in_hook || !ft_cache::g_cache_active || !face) {
        return ft_cache::g_ft.load_glyph(face, glyph_index, load_flags);
    }
    auto it = ft_cache::g_state.active_faces.find(face);
    if (it == ft_cache::g_state.active_faces.end()) {
        ft_cache::HookGuard guard;
        return ft_cache::g_ft.load_glyph(face, glyph_index, load_flags);
    }
    auto &af = it->second;
    ft_cache::g_state.restore_bitmap(face, af);
    af.has_pending = false;

    if (af.font_id == 0 || !af.has_transform || !face->size || !face->glyph ||
        load_flags != ft_cache::POPPLER_SPLASH_AA_LOAD_FLAGS) {
        ft_cache::HookGuard guard;
        return ft_cache::g_ft.load_glyph(face, glyph_index, load_flags);
    }

    const FT_Size_Metrics &m = face->size->metrics;
    ft_cache::GlyphKey key{
        af.font_id,
        glyph_index,
        load_flags,
        m.x_ppem,
        m.y_ppem,
        m.x_scale,
        m.y_scale,
        af.matrix.xx,
        af.matrix.xy,
        af.matrix.yx,
        af.matrix.yy,
        af.delta.x,
        af.delta.y,
    };

    auto cit = ft_cache::g_state.cbox_cache.find(key);
    if (cit != ft_cache::g_state.cbox_cache.end()) {
        af.has_pending  = true;
        af.materialized = false;
        af.pending_key  = key;
        af.pending_cbox = cit->second;
        return 0;
    }

    FT_Error err;
    {
        ft_cache::HookGuard guard;
        err = ft_cache::g_ft.load_glyph(face, glyph_index, load_flags);
    }
    if (err == 0) {
        af.has_pending  = true;
        af.materialized = true;
        af.pending_key  = key;
    }
    return err;
}

void FT_Outline_Get_CBox(const FT_Outline *outline, FT_BBox *acbox) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.outline_get_cbox) return;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && outline && acbox) {
        auto oit = ft_cache::g_state.outline_to_face.find(outline);
        if (oit != ft_cache::g_state.outline_to_face.end()) {
            auto fit = ft_cache::g_state.active_faces.find(oit->second);
            if (fit != ft_cache::g_state.active_faces.end() && fit->second.has_pending) {
                auto &af = fit->second;
                if (!af.materialized) {
                    *acbox = af.pending_cbox;
                    return;
                }
                {
                    ft_cache::HookGuard guard;
                    ft_cache::g_ft.outline_get_cbox(outline, acbox);
                }
                if (ft_cache::g_state.cbox_cache.size() >= ft_cache::MAX_CBOX_ENTRIES) {
                    ft_cache::g_state.cbox_cache.clear();
                }
                ft_cache::g_state.cbox_cache[af.pending_key] = *acbox;
                af.pending_cbox = *acbox;
                return;
            }
        }
    }
    ft_cache::HookGuard guard;
    ft_cache::g_ft.outline_get_cbox(outline, acbox);
}

FT_Error FT_Render_Glyph(FT_GlyphSlot slot, int32_t render_mode) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.render_glyph) return -1;
    if (ft_cache::g_in_hook || !ft_cache::g_cache_active || !slot) {
        return ft_cache::g_ft.render_glyph(slot, render_mode);
    }
    auto sit = ft_cache::g_state.slot_to_face.find(slot);
    if (sit == ft_cache::g_state.slot_to_face.end()) {
        ft_cache::HookGuard guard;
        return ft_cache::g_ft.render_glyph(slot, render_mode);
    }
    FT_Face face = sit->second;
    auto fit = ft_cache::g_state.active_faces.find(face);
    if (fit == ft_cache::g_state.active_faces.end() || !fit->second.has_pending) {
        ft_cache::HookGuard guard;
        return ft_cache::g_ft.render_glyph(slot, render_mode);
    }
    auto &af = fit->second;

    ft_cache::BitmapKey bkey{af.pending_key, render_mode};
    auto bit = ft_cache::g_state.bitmap_cache.find(bkey);
    if (bit != ft_cache::g_state.bitmap_cache.end()) {
        if (!af.bitmap_swapped) {
            af.saved_bitmap   = slot->bitmap;
            af.saved_left     = slot->bitmap_left;
            af.saved_top      = slot->bitmap_top;
            af.bitmap_swapped = true;
        }
        auto &cb = bit->second;
        slot->bitmap.rows         = cb.rows;
        slot->bitmap.width        = cb.width;
        slot->bitmap.pitch        = cb.pitch;
        slot->bitmap.buffer       = cb.pixels.empty() ? nullptr : cb.pixels.data();
        slot->bitmap.num_grays    = cb.num_grays;
        slot->bitmap.pixel_mode   = cb.pixel_mode;
        slot->bitmap.palette_mode = cb.palette_mode;
        slot->bitmap.palette      = nullptr;
        slot->bitmap_left         = cb.bitmap_left;
        slot->bitmap_top          = cb.bitmap_top;
        return 0;
    }

    FT_Error err = ft_cache::g_state.materialize(face, af);
    if (err != 0) return err;
    {
        ft_cache::HookGuard guard;
        err = ft_cache::g_ft.render_glyph(slot, render_mode);
    }
    if (err == 0 && slot->bitmap.pitch >= 0 && slot->bitmap.palette == nullptr) {
        const size_t pitch = static_cast<size_t>(slot->bitmap.pitch);
        const size_t rows  = static_cast<size_t>(slot->bitmap.rows);
        const bool size_ok = (rows == 0) || (pitch <= ft_cache::MAX_SINGLE_BITMAP_BYTES / rows);
        const size_t bytes = size_ok ? (pitch * rows) : 0;
        if (size_ok && (bytes == 0 || slot->bitmap.buffer != nullptr)) {
            if (ft_cache::g_state.bitmap_cache.size() >= ft_cache::MAX_BITMAP_ENTRIES ||
                ft_cache::g_state.total_bitmap_bytes + bytes > ft_cache::MAX_TOTAL_BITMAP_BYTES) {
                ft_cache::g_state.restore_all_swapped();
                ft_cache::g_state.bitmap_cache.clear();
                ft_cache::g_state.total_bitmap_bytes = 0;
            }
            ft_cache::CachedBitmap cb;
            cb.rows         = slot->bitmap.rows;
            cb.width        = slot->bitmap.width;
            cb.pitch        = slot->bitmap.pitch;
            cb.num_grays    = slot->bitmap.num_grays;
            cb.pixel_mode   = slot->bitmap.pixel_mode;
            cb.palette_mode = slot->bitmap.palette_mode;
            cb.bitmap_left  = slot->bitmap_left;
            cb.bitmap_top   = slot->bitmap_top;
            if (bytes > 0) {
                cb.pixels.assign(slot->bitmap.buffer, slot->bitmap.buffer + bytes);
                ft_cache::g_state.total_bitmap_bytes += bytes;
            }
            ft_cache::g_state.bitmap_cache.emplace(bkey, std::move(cb));
        }
    }
    return err;
}

FT_Error FT_Get_Glyph(FT_GlyphSlot slot, void *aglyph) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.get_glyph) return -1;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && slot) {
        auto sit = ft_cache::g_state.slot_to_face.find(slot);
        if (sit != ft_cache::g_state.slot_to_face.end()) {
            auto fit = ft_cache::g_state.active_faces.find(sit->second);
            if (fit != ft_cache::g_state.active_faces.end()) {
                FT_Error err = ft_cache::g_state.materialize(sit->second, fit->second);
                if (err != 0) return err;
            }
        }
    }
    ft_cache::HookGuard guard;
    return ft_cache::g_ft.get_glyph(slot, aglyph);
}

FT_Error FT_Outline_Decompose(FT_Outline *outline, const void *func_interface, void *user) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.outline_decompose) return -1;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && outline) {
        auto oit = ft_cache::g_state.outline_to_face.find(outline);
        if (oit != ft_cache::g_state.outline_to_face.end()) {
            auto fit = ft_cache::g_state.active_faces.find(oit->second);
            if (fit != ft_cache::g_state.active_faces.end()) {
                FT_Error err = ft_cache::g_state.materialize(oit->second, fit->second);
                if (err != 0) return err;
            }
        }
    }
    ft_cache::HookGuard guard;
    return ft_cache::g_ft.outline_decompose(outline, func_interface, user);
}

FT_Error FT_Outline_Check(FT_Outline *outline) {
    ft_cache::g_ft.init();
    if (!ft_cache::g_ft.outline_check) return -1;
    if (!ft_cache::g_in_hook && ft_cache::g_cache_active && outline) {
        auto oit = ft_cache::g_state.outline_to_face.find(outline);
        if (oit != ft_cache::g_state.outline_to_face.end()) {
            auto fit = ft_cache::g_state.active_faces.find(oit->second);
            if (fit != ft_cache::g_state.active_faces.end()) {
                FT_Error err = ft_cache::g_state.materialize(oit->second, fit->second);
                if (err != 0) return err;
            }
        }
    }
    ft_cache::HookGuard guard;
    return ft_cache::g_ft.outline_check(outline);
}

}  // extern "C"

#else
namespace ft_cache {
inline void init_and_verify() {}
inline void finish_request() {}
}  // namespace ft_cache
#endif

namespace {

using namespace lrs_worker;

constexpr size_t WARM_BUF_KEEP_CAP = 16u * 1024u * 1024u;
constexpr size_t STREAM_CHUNK_BYTES = 65536u;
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

bool write_all_raw(int fd, const uint8_t *buf, size_t len) {
    size_t off = 0;
    while (off < len) {
        ssize_t written = ::write(fd, buf + off, len - off);
        if (written < 0) {
            if (errno == EINTR) continue;
            return false;
        }
        if (written == 0) return false;
        off += static_cast<size_t>(written);
    }
    return true;
}

void encode_pixel_header(uint32_t request_id, Status status, uint32_t width, uint32_t height,
                         size_t payload_len, uint8_t raw[RESP_HEADER_BYTES]) {
    ResponseHeader hdr;
    hdr.proto_version = PROTO_VERSION;
    hdr.status        = static_cast<uint16_t>(status);
    hdr.request_id    = request_id;
    hdr.width         = width;
    hdr.height        = height;
    hdr.payload_len   = static_cast<uint32_t>(payload_len);
    encode_response_header(hdr, raw);
}

bool send_pixels(int fd, uint32_t request_id, Status status, uint32_t width, uint32_t height,
                 const uint8_t *pixels, size_t payload_len) {
    uint8_t raw[RESP_HEADER_BYTES];
    encode_pixel_header(request_id, status, width, height, payload_len, raw);
    return write_all_iov(fd, raw, RESP_HEADER_BYTES, pixels, payload_len);
}

void maybe_shrink_warm_buf(std::vector<uint8_t> &buf) {
    if (buf.capacity() > WARM_BUF_KEEP_CAP) {
        std::vector<uint8_t>().swap(buf);
    }
}

bool rgb24_row_is_grayscale(const uint8_t *src, uint32_t width) {
    const uint32_t n8 = width & ~7u;
    uint32_t x = 0;
    for (; x < n8; x += 8) {
        const uint8_t *p = src + static_cast<size_t>(x) * 3u;
        uint64_t w0, w1, w2;
        std::memcpy(&w0, p, 8);
        std::memcpy(&w1, p + 8, 8);
        std::memcpy(&w2, p + 16, 8);
        if ((w0 & w1 & w2) == UINT64_MAX) {
            continue;
        }
        if (p[0] != p[1] || p[1] != p[2] ||
            p[3] != p[4] || p[4] != p[5] ||
            p[6] != p[7] || p[7] != p[8] ||
            p[9] != p[10] || p[10] != p[11] ||
            p[12] != p[13] || p[13] != p[14] ||
            p[15] != p[16] || p[16] != p[17] ||
            p[18] != p[19] || p[19] != p[20] ||
            p[21] != p[22] || p[22] != p[23]) {
            return false;
        }
    }
    for (; x < width; ++x) {
        const uint8_t *p = src + static_cast<size_t>(x) * 3u;
        if (p[0] != p[1] || p[1] != p[2]) {
            return false;
        }
    }
    return true;
}

bool try_pack_rgb24_to_gray8(const poppler::image &img, std::vector<uint8_t> &out) {
    const uint32_t width = static_cast<uint32_t>(img.width());
    const uint32_t height = static_cast<uint32_t>(img.height());
    const size_t stride = static_cast<size_t>(img.bytes_per_row());
    const uint8_t *base_src = reinterpret_cast<const uint8_t *>(img.const_data());

    // Fast sampled probe so colored pages skip writing the gray buffer.
    const uint32_t step = (height >= 16u) ? (height / 16u) : 1u;
    for (uint32_t py = 0; py < height; py += step) {
        if (!rgb24_row_is_grayscale(base_src + static_cast<size_t>(py) * stride, width)) {
            return false;
        }
    }

    const size_t gray_bytes = static_cast<size_t>(width) * static_cast<size_t>(height);
    out.resize(gray_bytes);
    uint8_t *base_dst = out.data();
    const uint32_t n8 = width & ~7u;
    constexpr uint64_t kWhite8 = UINT64_MAX;

    for (uint32_t y = 0; y < height; ++y) {
        const uint8_t *src = base_src + static_cast<size_t>(y) * stride;
        uint8_t *dst = base_dst + static_cast<size_t>(y) * width;
        uint32_t x = 0;
        for (; x < n8; x += 8) {
            const uint8_t *p = src + static_cast<size_t>(x) * 3u;
            uint64_t w0, w1, w2;
            std::memcpy(&w0, p, 8);
            std::memcpy(&w1, p + 8, 8);
            std::memcpy(&w2, p + 16, 8);
            if ((w0 & w1 & w2) == kWhite8) {
                std::memcpy(dst + x, &kWhite8, 8);
            } else {
                if (p[0] != p[1] || p[1] != p[2] ||
                    p[3] != p[4] || p[4] != p[5] ||
                    p[6] != p[7] || p[7] != p[8] ||
                    p[9] != p[10] || p[10] != p[11] ||
                    p[12] != p[13] || p[13] != p[14] ||
                    p[15] != p[16] || p[16] != p[17] ||
                    p[18] != p[19] || p[19] != p[20] ||
                    p[21] != p[22] || p[22] != p[23]) {
                    return false;
                }
                dst[x + 0] = p[0];
                dst[x + 1] = p[3];
                dst[x + 2] = p[6];
                dst[x + 3] = p[9];
                dst[x + 4] = p[12];
                dst[x + 5] = p[15];
                dst[x + 6] = p[18];
                dst[x + 7] = p[21];
            }
        }
        for (; x < width; ++x) {
            const uint8_t *p = src + static_cast<size_t>(x) * 3u;
            if (p[0] != p[1] || p[1] != p[2]) {
                return false;
            }
            dst[x] = p[0];
        }
    }
    return true;
}

bool send_strided_chunked(int fd, uint32_t request_id, Status status, uint32_t width, uint32_t height,
                          const uint8_t *base_src, size_t row_bytes, size_t stride,
                          uint8_t *stage, size_t stage_cap) {
    const size_t payload_len = row_bytes * static_cast<size_t>(height);
    encode_pixel_header(request_id, status, width, height, payload_len, stage);
    size_t pos = RESP_HEADER_BYTES;

    for (uint32_t y = 0; y < height; ++y) {
        if (row_bytes > stage_cap - pos) {
            if (!write_all_raw(fd, stage, pos)) return false;
            pos = 0;
        }
        std::memcpy(stage + pos, base_src + static_cast<size_t>(y) * stride, row_bytes);
        pos += row_bytes;
    }
    if (pos > 0) {
        if (!write_all_raw(fd, stage, pos)) return false;
    }
    return true;
}

bool send_gray8_as_rgba8888_chunked(int fd, uint32_t request_id, const poppler::image &img,
                                    uint8_t *stage, size_t stage_cap) {
    const uint32_t width = static_cast<uint32_t>(img.width());
    const uint32_t height = static_cast<uint32_t>(img.height());
    const size_t stride = static_cast<size_t>(img.bytes_per_row());
    const size_t dst_row = static_cast<size_t>(width) * 4u;
    const size_t payload_len = dst_row * static_cast<size_t>(height);
    const uint8_t *base_src = reinterpret_cast<const uint8_t *>(img.const_data());

    encode_pixel_header(request_id, Status::Ok, width, height, payload_len, stage);
    size_t pos = RESP_HEADER_BYTES;

    for (uint32_t y = 0; y < height; ++y) {
        if (dst_row > stage_cap - pos) {
            if (!write_all_raw(fd, stage, pos)) return false;
            pos = 0;
        }
        const uint8_t *src = base_src + static_cast<size_t>(y) * stride;
        uint8_t *dst = stage + pos;
        for (uint32_t x = 0; x < width; ++x) {
            const uint8_t g = src[x];
            uint8_t *q = dst + static_cast<size_t>(x) * 4u;
            q[0] = g;
            q[1] = g;
            q[2] = g;
            q[3] = 255u;
        }
        pos += dst_row;
    }
    if (pos > 0) {
        if (!write_all_raw(fd, stage, pos)) return false;
    }
    return true;
}

bool send_rgb24_as_rgba8888_chunked(int fd, uint32_t request_id, const poppler::image &img,
                                    uint8_t *stage, size_t stage_cap) {
    const uint32_t width = static_cast<uint32_t>(img.width());
    const uint32_t height = static_cast<uint32_t>(img.height());
    const size_t stride = static_cast<size_t>(img.bytes_per_row());
    const size_t dst_row = static_cast<size_t>(width) * 4u;
    const size_t payload_len = dst_row * static_cast<size_t>(height);
    const uint8_t *base_src = reinterpret_cast<const uint8_t *>(img.const_data());

    encode_pixel_header(request_id, Status::Ok, width, height, payload_len, stage);
    size_t pos = RESP_HEADER_BYTES;

    for (uint32_t y = 0; y < height; ++y) {
        if (dst_row > stage_cap - pos) {
            if (!write_all_raw(fd, stage, pos)) return false;
            pos = 0;
        }
        const uint8_t *src = base_src + static_cast<size_t>(y) * stride;
        uint8_t *dst = stage + pos;
        for (uint32_t x = 0; x < width; ++x) {
            const uint8_t *p = src + static_cast<size_t>(x) * 3u;
            uint8_t *q = dst + static_cast<size_t>(x) * 4u;
            q[0] = p[0];
            q[1] = p[1];
            q[2] = p[2];
            q[3] = 255u;
        }
        pos += dst_row;
    }
    if (pos > 0) {
        if (!write_all_raw(fd, stage, pos)) return false;
    }
    return true;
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

    ft_cache::init_and_verify();

    DebugCapture debug_cap;
    poppler::set_debug_error_function(poppler_debug_callback, &debug_cap);

    // Reusable page renderers matching pinned pdftoppm defaults (graphics+text AA on, hinting off).
    poppler::page_renderer renderer;
    renderer.set_paper_color(0xffffffffu);
    renderer.set_image_format(poppler::image::format_rgb24);
    renderer.set_line_mode(poppler::page_renderer::line_default);
    renderer.set_render_hint(poppler::page_renderer::antialiasing, true);
    renderer.set_render_hint(poppler::page_renderer::text_antialiasing, true);
    renderer.set_render_hint(poppler::page_renderer::text_hinting, false);

    poppler::page_renderer gray_renderer;
    gray_renderer.set_paper_color(0xffffffffu);
    gray_renderer.set_image_format(poppler::image::format_gray8);
    gray_renderer.set_line_mode(poppler::page_renderer::line_default);
    gray_renderer.set_render_hint(poppler::page_renderer::antialiasing, true);
    gray_renderer.set_render_hint(poppler::page_renderer::text_antialiasing, true);
    gray_renderer.set_render_hint(poppler::page_renderer::text_hinting, false);

    // Send startup handshake once Poppler is initialized and ready.
    // Default v1 hello flags stay strictly 0x0001 so older clients that reject
    // unknown hello bits continue working unchanged; newer clients opt in per
    // child via ENV_ADVERTISE_COMPACT_PIXELS=1 and ENV_ADVERTISE_GRAY_HINT=1.
    const char *compact_env = std::getenv(ENV_ADVERTISE_COMPACT_PIXELS);
    const bool advertise_compact =
        (compact_env != nullptr && std::strcmp(compact_env, "1") == 0);
    const char *gray_env = std::getenv(ENV_ADVERTISE_GRAY_HINT);
    const bool advertise_gray_hint =
        (gray_env != nullptr && std::strcmp(gray_env, "1") == 0);

    HelloFrame hello;
    hello.proto_version = PROTO_VERSION;
    hello.poppler_major = static_cast<uint16_t>(v_maj);
    hello.poppler_minor = static_cast<uint16_t>(v_min);
    hello.poppler_micro = static_cast<uint16_t>(v_mic);
    hello.flags         = HELLO_FLAG_CAN_RENDER |
                          (advertise_compact ? HELLO_FLAG_COMPACT_PIXELS : 0u) |
                          (advertise_gray_hint ? HELLO_FLAG_GRAY_HINT : 0u);

    uint8_t hello_raw[HELLO_HEADER_BYTES];
    encode_hello(hello, hello_raw);
    if (!write_all_iov(proto_out, hello_raw, HELLO_HEADER_BYTES, nullptr, 0)) {
        return 6;
    }

    std::vector<uint8_t> pdf_buf;
    std::vector<uint8_t> rgba_buf;
    std::vector<uint8_t> stream_stage(STREAM_CHUNK_BYTES);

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
        if (!decode_request_header(req_raw, req) ||
            (((req.flags & REQ_FLAG_COMPACT_PIXELS) != 0) && !advertise_compact) ||
            (((req.flags & REQ_FLAG_GRAYSCALE_HINT) != 0) && !advertise_gray_hint)) {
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

        const bool use_gray_hint = (req.flags & REQ_FLAG_GRAYSCALE_HINT) != 0;
        const poppler::image::format_enum expected_fmt =
            use_gray_hint ? poppler::image::format_gray8 : poppler::image::format_rgb24;
        const uint32_t expected_bpp = use_gray_hint ? 1u : 3u;
        const double dpi_d = static_cast<double>(req.dpi);
        poppler::image image = (use_gray_hint ? gray_renderer : renderer).render_page(
            page.get(), dpi_d, dpi_d, rx, ry, rw, rh, poppler::rotate_0);

        // Explicitly destroy page and doc before serialization/next request.
        page.reset();
        doc.reset();
        ft_cache::finish_request();
        maybe_shrink_warm_buf(pdf_buf);

        if (!image.is_valid() || image.format() != expected_fmt ||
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
            image.bytes_per_row() < static_cast<int>(out_w * expected_bpp)) {
            if (!send_error(proto_out, req.request_id, Status::RenderFailed,
                            "rendered image dimensions or stride exceed bounds")) {
                return 14;
            }
            continue;
        }

        const bool want_compact = (req.flags & REQ_FLAG_COMPACT_PIXELS) != 0;
        const size_t min_stage = static_cast<size_t>(out_w) * 4u + RESP_HEADER_BYTES;
        if (stream_stage.size() < min_stage) {
            stream_stage.resize(min_stage);
        }
        if (use_gray_hint) {
            if (want_compact) {
                const size_t tight_row = static_cast<size_t>(out_w);
                const size_t gray_bytes = tight_row * static_cast<size_t>(out_h);
                if (static_cast<size_t>(image.bytes_per_row()) == tight_row) {
                    if (!send_pixels(proto_out, req.request_id, Status::OkGray8, out_w, out_h,
                                     reinterpret_cast<const uint8_t *>(image.const_data()),
                                     gray_bytes)) {
                        return 15;
                    }
                } else {
                    if (!send_strided_chunked(
                            proto_out, req.request_id, Status::OkGray8, out_w, out_h,
                            reinterpret_cast<const uint8_t *>(image.const_data()),
                            tight_row, static_cast<size_t>(image.bytes_per_row()),
                            stream_stage.data(), stream_stage.size())) {
                        return 15;
                    }
                }
            } else {
                if (!send_gray8_as_rgba8888_chunked(
                        proto_out, req.request_id, image,
                        stream_stage.data(), stream_stage.size())) {
                    return 15;
                }
            }
        } else if (want_compact) {
            const size_t retained_gray_capacity = rgba_buf.capacity();
            if (try_pack_rgb24_to_gray8(image, rgba_buf)) {
                if (!send_pixels(proto_out, req.request_id, Status::OkGray8, out_w, out_h,
                                 rgba_buf.data(), rgba_buf.size())) {
                    return 15;
                }
            } else {
                // A sampled probe can miss color. Keep only previously warm scratch.
                if (rgba_buf.capacity() > retained_gray_capacity) {
                    std::vector<uint8_t>().swap(rgba_buf);
                }
                const size_t tight_row = static_cast<size_t>(out_w) * 3u;
                const size_t rgb_bytes = tight_row * static_cast<size_t>(out_h);
                if (static_cast<size_t>(image.bytes_per_row()) == tight_row) {
                    if (!send_pixels(proto_out, req.request_id, Status::OkRgb24, out_w, out_h,
                                     reinterpret_cast<const uint8_t *>(image.const_data()),
                                     rgb_bytes)) {
                        return 15;
                    }
                } else {
                    if (!send_strided_chunked(
                            proto_out, req.request_id, Status::OkRgb24, out_w, out_h,
                            reinterpret_cast<const uint8_t *>(image.const_data()),
                            tight_row, static_cast<size_t>(image.bytes_per_row()),
                            stream_stage.data(), stream_stage.size())) {
                        return 15;
                    }
                }
            }
        } else {
            if (!send_rgb24_as_rgba8888_chunked(
                    proto_out, req.request_id, image,
                    stream_stage.data(), stream_stage.size())) {
                return 15;
            }
        }
        maybe_shrink_warm_buf(rgba_buf);
        if (stream_stage.capacity() > STREAM_CHUNK_BYTES) {
            std::vector<uint8_t>(STREAM_CHUNK_BYTES).swap(stream_stage);
        }
    }
}
