// SPDX-License-Identifier: GPL-3.0-or-later
// Independent linear RGB decoder. LibRaw under LGPL 2.1.
#include <libraw/libraw.h>
#include <cstdio>
#include "opcode2.hpp"
#include <vector>
#include <cstring>
#include <cmath>
#include <algorithm>
#ifdef _WIN32
#define NOMINMAX
#include <windows.h>
#include <io.h>
#include <fcntl.h>
#endif
// AHD works in neutral sensor space. Apply WB only for highlight recovery.
// Reserve room for OpcodeList2 before AHD, then undo WB on the final RGB16.
class CameraInput final : public LibRaw {
    std::vector<sensor::Grid> grids;
    float reserve=1;
    float undo[3]={1,1,1};
    float recovery[3]={1,1,1};
    void finishAhd() {
        // LibRaw skips its median branch when a post-interpolation hook is set.
        median_filter();
        auto &s=imgdata.sizes;
        for(size_t i=0;i<size_t(s.width)*s.height;++i)
            for(int c=0;c<3;++c)
                imgdata.image[i][c]=static_cast<unsigned short>(imgdata.image[i][c]*recovery[c]+.5f);
        for(int c=0;c<3;++c) imgdata.color.pre_mul[c]=recovery[c]/reserve;
    }
    void correct() {
        auto &s=imgdata.sizes;
        auto w=s.iwidth,h=s.iheight;
        if(w!=s.width || h!=s.height || !imgdata.image) return;
        std::vector<float> row(w);
        for(unsigned y=0;y<h;++y) {
            std::fill(row.begin(),row.end(),1.f);
            for(const auto &grid:grids) {
                if(y<grid.top || y>=grid.bottom || (y-grid.top)%grid.dy) continue;
                for(unsigned x=grid.left;x<grid.right;x+=grid.dx)
                    row[x]*=grid.value(y,x,h,w);
            }
            for(unsigned x=0;x<w;++x) {
                auto &v=imgdata.image[size_t(y)*w+x][COLOR(y,x)];
                v=static_cast<unsigned short>(std::min(65535.f,v*std::min(row[x],reserve)/reserve+.5f));
            }
        }

    }
public:
    float prepare(const float *wb,bool adaptive) {
        auto &id=imgdata.idata;
        if(id.filters<=1000 || id.colors!=3 || !imgdata.rawdata.raw_image) return 1;
        auto &p=imgdata.params;
        const auto lo=*std::min_element(wb,wb+3), hi=*std::max_element(wb,wb+3);
        if(lo<1e-4f || hi/lo>32) throw std::invalid_argument("Invalid camera white balance");
        for(int i=0;i<3;++i) {
            recovery[i]=wb[i]/hi;
            undo[i]=lo/wb[i];
        }
        callbacks.post_interpolate_cb=[](void *p){static_cast<CameraInput*>(static_cast<LibRaw*>(p))->finishAhd();};
        p.highlight=3;
        p.med_passes=(!adaptive && imgdata.other.iso_speed>=800)?2:1;
        // Preserve neutral AHD input. FBDD shifted red on ISO 3200 Canon samples.
        p.fbdd_noiserd=0;
        if(!id.dng_version) return hi/lo;
        auto &op=imgdata.color.dng_levels.rawopcodes[1];
        grids=sensor::parse(op.data,op.len,imgdata.sizes.height,imgdata.sizes.width);
        if(!grids.empty()){
            // Upper bound per Bayer site, including stacked corrections.
            float bound[4]={1,1,1,1};
            for(const auto &g:grids) for(unsigned k=0;k<4;++k){
                if(g.dy%2==0 && g.top%2!=k/2) continue;
                if(g.dx%2==0 && g.left%2!=k%2) continue;
                bound[k]*=g.peak;
                if(bound[k]>32) throw std::invalid_argument("Excessive stacked DNG gain");
                reserve=std::max(reserve,bound[k]);
            }
            callbacks.pre_preinterpolate_cb=[](void *p){static_cast<CameraInput*>(static_cast<LibRaw*>(p))->correct();};
        }
        return reserve*hi/lo;
    }
    void unbalance(libraw_processed_image_t *image) const {
        auto data=reinterpret_cast<unsigned short*>(image->data);
        for(size_t i=0;i<image->data_size/2;++i)
            data[i]=static_cast<unsigned short>(data[i]*undo[i%3]+.5f);
    }
};
int main(int argc,char** argv){
#ifdef _WIN32
 _setmode(_fileno(stdin),_O_BINARY);
 _setmode(_fileno(stdout),_O_BINARY);
#endif
 if(argc!=2)return 1;
 const bool adaptive=!strcmp(argv[1],"anycam-adaptive");
 const bool camera=adaptive||!strcmp(argv[1],"anycam"),automatic=!strcmp(argv[1],"auto");
 if(!camera && !automatic && strcmp(argv[1],"camera"))return 1;
 std::vector<unsigned char> file;
 unsigned char block[65536];
 while(size_t n=fread(block,1,sizeof(block),stdin)){
  if(file.size()+n>550000000)return 2;
  file.insert(file.end(),block,block+n);
 }
 CameraInput raw;
 auto check=[](int rc){if(rc){fprintf(stderr,"%s\n",libraw_strerror(rc));std::exit(3);}};
 check(raw.open_buffer(file.data(),file.size()));
 auto &s=raw.imgdata.sizes;
 if(uint64_t(s.raw_width)*s.raw_height>160000000||uint64_t(s.width)*s.height>110000000)return 4;
#ifdef _WIN32
 if(uint64_t(s.width)*s.height>80000000){
  MEMORYSTATUSEX mem{};mem.dwLength=sizeof(mem);
  if(!GlobalMemoryStatusEx(&mem)||mem.ullAvailPhys<uint64_t(s.width)*s.height*96){fprintf(stderr,"Insufficient RAM for large RAW");return 5;}
 }
#endif
 auto &p=raw.imgdata.params;
 p.output_bps=16;p.output_color=camera?0:1;p.no_auto_bright=1;
 p.gamm[0]=p.gamm[1]=1.0;p.user_qual=3;
 p.use_camera_wb=!camera&&!automatic;p.use_auto_wb=automatic;
 if(camera)for(float &v:p.user_mul)v=1.f;
 check(raw.unpack());
 float wb[]={1,1,1};
 if(camera)for(int i=0;i<3;i++){
  wb[i]=raw.imgdata.color.cam_mul[i];
  if(!std::isfinite(wb[i])||wb[i]<=0)return 5;
 }
 float extra[5]={0,1,NAN,float(raw.imgdata.color.black),float(raw.imgdata.color.maximum)};
 if(camera){
  p.adjust_maximum_thr=0; p.gamm[2]=p.gamm[3]=1.;
  float bias=raw.imgdata.color.dng_levels.baseline_exposure;
  if(raw.imgdata.idata.dng_version && std::isfinite(bias)&&fabs(bias)<=16)extra[0]=bias;
  auto &m=raw.imgdata.other;
  if(m.aperture>0&&m.shutter>0&&m.iso_speed>0)
   extra[2]=std::log2(double(m.aperture)*m.aperture/m.shutter)-std::log2(m.iso_speed/100.);
  try { extra[1]=raw.prepare(wb,adaptive); }
  catch(const std::invalid_argument &e){fprintf(stderr,"%s",e.what());return 8;}
 }
 check(raw.dcraw_process());

 int rc=0;
 auto img=raw.dcraw_make_mem_image(&rc);
 check(rc);
 if(!img||img->type!=LIBRAW_IMAGE_BITMAP||img->bits!=16||img->colors!=3||
 img->data_size!=6ull*img->width*img->height)return 6;
 if(camera)raw.unbalance(img);
 uint32_t head[]={0x31574152u,img->width,img->height};
 if(camera)head[0]=0x32574152u;
 fwrite(head,sizeof(head),1,stdout);fwrite(wb,sizeof(wb),1,stdout);
 if(camera)fwrite(extra,sizeof(extra),1,stdout);
 auto count=fwrite(img->data,1,img->data_size,stdout);
 bool ok=count==img->data_size;
 LibRaw::dcraw_clear_mem(img);
 return ok?0:7;
}
