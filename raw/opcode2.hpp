// SPDX-License-Identifier: GPL-3.0-or-later
// DNG specification, OpcodeList2, GainMap (opcode 9). One-plane CFA.
#pragma once
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <stdexcept>
#include <vector>

namespace sensor {
struct Reader {
    const unsigned char* bytes;
    size_t left;
    Reader slice(size_t n) {
        if(n>left) throw std::invalid_argument("truncated DNG opcode");
        Reader r{bytes,n};
        bytes+=n;
        left-=n;
        return r;
    }
    uint32_t word() {
        auto p=slice(4).bytes;
        return uint32_t(p[0])<<24 | uint32_t(p[1])<<16 | uint32_t(p[2])<<8 | p[3];
    }
    template<class T> T number() {
        uint64_t bits=word();
        T result;
        if constexpr(sizeof(T)==8) {
            bits=(bits<<32)|word();
            std::memcpy(&result,&bits,8);
        } else {
            uint32_t v=bits;
            std::memcpy(&result,&v,4);
        }
        if(!std::isfinite(result)) throw std::invalid_argument("nonfinite DNG value");
        return result;
    }
};
struct Axis {
    unsigned count;
    double spacing,origin;
    double at(unsigned pixel,unsigned length) const {
        return count==1 ? 0 : std::clamp(((pixel+.5)/length-origin)/spacing,0.,double(count-1));
    }
};
struct Grid {
    unsigned top,left,bottom,right,dy,dx;
    Axis y,x;
    std::vector<float> samples;
    float peak=1;
    float value(unsigned row,unsigned col,unsigned height,unsigned width) const {
        double a=y.at(row,height), b=x.at(col,width);
        unsigned i=unsigned(a), j=unsigned(b);
        auto horizontal=[&](unsigned r) {
            auto p=samples.data()+r*x.count;
            return p[j]+(b-j)*(p[std::min(j+1,x.count-1)]-p[j]);
        };
        return (1-(a-i))*horizontal(i)+(a-i)*horizontal(std::min(i+1,y.count-1));
    }
};
inline std::vector<Grid> parse(const void* ptr,size_t len,unsigned h,unsigned w) {
    std::vector<Grid> result;
    if(!ptr || !len) return result;
    Reader list{static_cast<const unsigned char*>(ptr),len};
    auto count=list.word();
    if(count>4096) throw std::invalid_argument("too many opcodes");
    for(unsigned k=0;k<count;++k) {
        auto id=list.word();
        list.slice(8);
        Reader in=list.slice(list.word());
        if(id!=9) continue;
        Grid g{};
        g.top=in.word(); g.left=in.word(); g.bottom=in.word(); g.right=in.word();
        auto plane=in.word(), planes=in.word();
        g.dy=in.word(); g.dx=in.word();
        g.y.count=in.word(); g.x.count=in.word();
        g.y.spacing=in.number<double>(); g.x.spacing=in.number<double>();
        g.y.origin=in.number<double>(); g.x.origin=in.number<double>();
        auto channels=in.word();
        if(plane || planes!=1 || channels!=1 || !g.dx || !g.dy ||
           g.dx>w || g.dy>h || g.top>=g.bottom || g.bottom>h ||
           g.left>=g.right || g.right>w || !g.y.count || !g.x.count ||
           g.x.spacing<=0 || g.y.spacing<=0 || result.size()>=16 ||
           in.left>16*1024*1024 || in.left%4 ||
           uint64_t(g.y.count)*g.x.count!=in.left/4)
            throw std::invalid_argument("unsupported DNG gain grid");
        g.samples.reserve(in.left/4);
        while(in.left) {
            float f=in.number<float>();
            if(f<=0 || f>32) throw std::invalid_argument("invalid DNG gain");
            g.peak=std::max(g.peak,f);
            g.samples.push_back(f);
        }
        result.push_back(std::move(g));
    }
    return result;
}
}
