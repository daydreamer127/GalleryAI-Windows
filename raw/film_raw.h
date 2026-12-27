// GalleryAI Android cc55bc5 hncsraw.cpp, GPL-3.0-or-later
#include "dng_gain_map.h"
#include "raw_highlight.h"
#include "raw_chroma_noise.h"
#include "raw_edge_chroma.h"
namespace {
class FilmRaw : public LibRaw {
public:
    void readDngNoiseProfile() {
        // LibRaw exposes unhandled TIFF tags while it reads the file headers.
        set_exifparser_handler([](void *context, int tag, int type, int count, unsigned order,
                                  void *stream, INT64) {
            auto &raw = *static_cast<FilmRaw *>(context);
            if ((tag & 0xffff) != 51041 || (tag >> 20) == 0 || type != 12 ||
                (count != 2 && count != 6) || raw.hasNoiseProfile ||
                (order != 0x4949 && order != 0x4d4d)) return;
            uint8_t bytes[6 * 8];
            auto &input = *static_cast<LibRaw_abstract_datastream *>(stream);
            if (input.read(bytes, 1, count * 8) != count * 8) return;
            float peak[2]{};
            for (int i = 0; i < count; ++i) {
                uint64_t bits = 0;
                for (int j = 0; j < 8; ++j) {
                    const int offset = order == 0x4949 ? 7 - j : j;
                    bits = (bits << 8) | bytes[i * 8 + offset];
                }
                double value;
                std::memcpy(&value, &bits, sizeof(value));
                if (!std::isfinite(value) || value < 0 || value > 0.1) return;
                peak[i % 2] = std::max(peak[i % 2], static_cast<float>(value));
            }
            raw.noiseShot = peak[0];
            raw.noiseRead = peak[1];
            raw.hasNoiseProfile = true;
        }, this);
    }

    void enableNeutralDemosaic(bool applyLensCorrection) {
        if (imgdata.idata.filters <= 1000 || imgdata.idata.colors != 3 ||
            !imgdata.rawdata.raw_image || imgdata.params.half_size) return;
        applyLens = applyLensCorrection;
        if (applyLens && imgdata.idata.dng_version) {
            const auto &data = imgdata.color.dng_levels.rawopcodes[1];
            maps = dng::readBayerGainMaps(static_cast<const uint8_t *>(data.data), data.len);
        } else {
            maps.clear();
        }
        const auto &camMul = imgdata.color.cam_mul;
        if (std::isfinite(camMul[1]) && camMul[1] > 0) {
            for (int c = 0; c < 3; ++c) {
                const float gain = camMul[c] / camMul[1];
                if (!std::isfinite(gain) || gain < 0.125f || gain > 8.0f) break;
                wb[c] = gain;
                hasWhiteBalance = c == 2;
            }
        }
        if (maps.empty() && !hasWhiteBalance) return;
        if (applyLens) {
            const float iso = imgdata.other.iso_speed;
            if (!hasNoiseProfile && std::isfinite(iso) && iso >= 800) {
                const float gain = std::min(iso / 800.0f, 5.0f);
                noiseShot = 0.00018f * gain;
                noiseRead = 0.0000005f * gain;
            }
        }
        callbacks.pre_scalecolors_cb = [](void *context) {
            auto &raw = *static_cast<FilmRaw *>(static_cast<LibRaw *>(context));
            raw.correctMosaic();
        };
        callbacks.post_interpolate_cb = [](void *context) {
            auto &raw = *static_cast<FilmRaw *>(static_cast<LibRaw *>(context));
            raw.finishDemosaic();
        };
    }

    float linearHeadroom() const { return headroom; }

private:
    using ClipWeights = std::array<uint8_t, 3>;
    std::vector<dng::GainMap> maps;
    std::vector<ClipWeights> clipping;
    std::array<float, 3> wb{1, 1, 1};
    std::array<float, 3> demosaicGain{1, 1, 1};
    std::array<float, 3> cameraGain{1, 1, 1};
    bool applyLens = false;
    bool hasWhiteBalance = false;
    bool balancedMosaic = false;
    bool hasNoiseProfile = false;
    float headroom = 1.0f;
    float balancedWhite = 0.0f;
    float noiseShot = 0.0f;
    float noiseRead = 0.0f;

    void correctMosaic() {
        auto &image = imgdata;
        const unsigned width = image.sizes.width;
        const unsigned height = image.sizes.height;
        const unsigned white = image.color.maximum;
        if (!image.image || !width || !height ||
            image.sizes.iwidth != width || image.sizes.iheight != height ||
            !white || white > 65535) return;

        // The four usual CFA gain maps are disjoint. Bound the product
        // per CFA parity so one map cannot consume another channel's headroom.
        std::array<float, 4> peak{1, 1, 1, 1};
        for (const auto &map : maps) {
            const float gain = std::max(1.0f, *std::max_element(map.gains.begin(), map.gains.end()));
            for (int parity = 0; parity < 4; ++parity) {
                if (!(map.rowPitch & 1) && (map.top & 1) != unsigned(parity / 2)) continue;
                if (!(map.colPitch & 1) && (map.left & 1) != unsigned(parity % 2)) continue;
                peak[parity] *= gain;
            }
        }
        const float mapHeadroom = *std::max_element(peak.begin(), peak.end());
        if (!std::isfinite(mapHeadroom) || mapHeadroom > 32.0f) return;
        const auto limits = std::minmax_element(wb.begin(), wb.end());
        if (hasWhiteBalance) {
            // AHD compares channel differences and Lab distances as it chooses
            // interpolation directions. Neutral edges must be neutral here.
            for (int c = 0; c < 3; ++c) {
                demosaicGain[c] = wb[c] / *limits.second;
                cameraGain[c] = *limits.first / wb[c];
            }
            balancedMosaic = true;
        }
        headroom = mapHeadroom * (balancedMosaic ? *limits.second / *limits.first : 1.0f);
        // White-balanced samples and highlight recovery fit within mapHeadroom.
        // Reserve the larger camera-space headroom only at the output boundary.
        balancedWhite = 65535.0f / mapHeadroom;
        const float encode = 65535.0f / (white * mapHeadroom);
        const size_t maskWidth = (width + 1) / 2;
        if (applyLens && hasWhiteBalance) clipping.resize(maskWidth * ((height + 1) / 2));
        auto &black = image.color.cblack;
        const unsigned blackRows = black[4];
        const unsigned blackCols = black[5];
        bool anyClipped = false;
        for (unsigned y = 0; y < height; ++y) {
            for (unsigned x = 0; x < width; ++x) {
                const int c = COLOR(y, x);
                const int channel = c == 3 ? 1 : c;
                auto &sample = image.image[size_t(y) * width + x][c];
                // LibRaw may defer part of a repeating black-level pattern
                // to scale_colors. Subtract it in sensor units before gain.
                const unsigned residual = black[c] + (blackRows && blackCols && size_t(blackRows) * blackCols <= 4096
                    ? black[6 + (y % blackRows) * blackCols + (x % blackCols)] : 0);
                const unsigned signal = sample > residual ? sample - residual : 0;
                if (!clipping.empty() && signal > white * 0.94f) {
                    auto &weight = clipping[size_t(y / 2) * maskWidth + x / 2][channel];
                    const auto value = static_cast<uint8_t>(dng::clippingWeight(signal, white) * 255 + 0.5f);
                    weight = std::max(weight, value);
                    anyClipped |= weight != 0;
                }
                sample = static_cast<unsigned short>(
                    std::min(65535.0f, std::min(signal, white) * encode * demosaicGain[channel] + 0.5f));
            }
        }
        if (!anyClipped) clipping.clear();
        for (const auto &map : maps) {
            dng::applyBayerGainMap(map, width, height, 65535, [&](int y, int x) -> unsigned short & {
                return image.image[size_t(y) * width + x][COLOR(y, x)];
            });
        }
        std::fill_n(black, 6, 0);
        image.color.maximum = 65535;
    }

    void finishDemosaic() {
        if (!balancedMosaic || imgdata.idata.colors != 3) return;
        // LibRaw normally runs this after interpolation, but registering a
        // post-interpolation callback takes that branch out of the pipeline.
        // Filter R-G and B-G once in white-balanced space, before film curves.
        imgdata.params.med_passes = 1;
        median_filter();
        dng::suppressEdgeChromaFringe(imgdata.image, imgdata.sizes.width, imgdata.sizes.height, balancedWhite);
        if (applyLens) {
            if (dng::chromaNoiseStrength(noiseShot, noiseRead) > 0) {
                const int width = imgdata.sizes.width;
                const int height = imgdata.sizes.height;
                std::vector<dng::ChromaSample> rows(size_t(dng::chromaRows) * width);
                dng::reduceChromaNoise(imgdata.image, width, height, rows.data(),
                                       balancedWhite, noiseShot, noiseRead);
            }
            restoreHighlights();
        }
        // Keep the JNI contract in camera RGB. DCP calibration applies the
        // white balance when it converts these pixels into the working gamut.
        const size_t count = size_t(imgdata.sizes.width) * imgdata.sizes.height;
        for (size_t i = 0; i < count; ++i) {
            for (int ch = 0; ch < 3; ++ch) {
                auto &value = imgdata.image[i][ch];
                value = static_cast<unsigned short>(value * cameraGain[ch] + 0.5f);
            }
        }
    }

    void restoreHighlights() {
        if (clipping.empty()) return;
        const int width = imgdata.sizes.width;
        const int height = imgdata.sizes.height;
        const int maskWidth = (width + 1) / 2;
        const int maskHeight = (height + 1) / 2;
        // Interpolate between block centers to avoid imprinting the 2x2
        // Bayer pattern on highlight boundaries.
        for (int y = 0; y < height; ++y) {
            const int row = y / 2;
            const int otherRow = std::clamp(row + (y % 2 ? 1 : -1), 0, maskHeight - 1);
            for (int x = 0; x < width; ++x) {
                const int col = x / 2;
                const int otherCol = std::clamp(col + (x % 2 ? 1 : -1), 0, maskWidth - 1);
                const auto &a = clipping[size_t(row) * maskWidth + col];
                const auto &b = clipping[size_t(row) * maskWidth + otherCol];
                const auto &c = clipping[size_t(otherRow) * maskWidth + col];
                const auto &d = clipping[size_t(otherRow) * maskWidth + otherCol];
                if (a == ClipWeights{} && b == ClipWeights{} &&
                    c == ClipWeights{} && d == ClipWeights{}) continue;
                std::array<float, 3> weight;
                for (int ch = 0; ch < 3; ++ch) {
                    weight[ch] = (9 * a[ch] + 3 * b[ch] + 3 * c[ch] + d[ch]) / (16.0f * 255.0f);
                }
                dng::recoverHighlight(imgdata.image[size_t(y) * width + x], {1, 1, 1}, weight);
            }
        }
        clipping.clear();
    }
};
} // namespace
