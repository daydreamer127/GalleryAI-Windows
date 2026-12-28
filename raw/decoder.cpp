// GalleryAI native RAW adapter. Linked to LibRaw under LGPL 2.1.
#include <libraw/libraw.h>
#include <cstdio>
#include "film_raw.h"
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
int main(int argc,char** argv){
#ifdef _WIN32
 _setmode(_fileno(stdin),_O_BINARY);
 _setmode(_fileno(stdout),_O_BINARY);
#endif
 if(argc!=2)return 1;
 const bool camera=!strcmp(argv[1],"android"),automatic=!strcmp(argv[1],"auto");
 if(!camera && !automatic && strcmp(argv[1],"camera"))return 1;
 std::vector<unsigned char> file;
 unsigned char block[65536];
 while(size_t n=fread(block,1,sizeof(block),stdin)){
  if(file.size()+n>550000000)return 2;
  file.insert(file.end(),block,block+n);
 }
 FilmRaw raw;
 if(camera)raw.readDngNoiseProfile();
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
  raw.enableNeutralDemosaic(raw.imgdata.idata.dng_version != 0);
 }
 check(raw.dcraw_process());
 extra[1]=raw.linearHeadroom();
 int rc=0;
 auto img=raw.dcraw_make_mem_image(&rc);
 check(rc);
 if(!img||img->type!=LIBRAW_IMAGE_BITMAP||img->bits!=16||img->colors!=3||
 img->data_size!=6ull*img->width*img->height)return 6;
 uint32_t head[]={0x31574152u,img->width,img->height};
 if(camera)head[0]=0x32574152u;
 fwrite(head,sizeof(head),1,stdout);fwrite(wb,sizeof(wb),1,stdout);
 if(camera)fwrite(extra,sizeof(extra),1,stdout);
 auto count=fwrite(img->data,1,img->data_size,stdout);
 bool ok=count==img->data_size;
 LibRaw::dcraw_clear_mem(img);
 return ok?0:7;
}
