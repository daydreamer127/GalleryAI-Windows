#define NOMINMAX
#include <windows.h>
#include <icm.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
using Microsoft::WRL::ComPtr;
#define CHECK(x) if(FAILED(x))return false
static bool device(ID3D11Device** d, ID3D11DeviceContext** c){
    D3D_FEATURE_LEVEL level=D3D_FEATURE_LEVEL_11_0;
    return SUCCEEDED(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,0,&level,1,D3D11_SDK_VERSION,d,nullptr,c));
}
// One readback per 512 x 512 block. Rust keeps the input intact for device-loss fallback.
static const char shader[]=R"(
StructuredBuffer<float4> source:register(t0);
RWStructuredBuffer<float4> dest:register(u0);
cbuffer Params:register(b0){float gain;float con;float saturation;float look;};
float3 sat(float3 a,float n){float y=dot(a,float3(.213,.715,.072));return y+n*(a-y);}
float3 lin(float3 a){return a<=.04045?a/12.92:pow((a+.055)/1.055,2.4);}
float3 enc(float3 a){return a<=.0031308?a*12.92:1.055*pow(max(a,0),1./2.4)-.055;}
[numthreads(256,1,1)]
void main(uint3 id:SV_DispatchThreadID){
 uint i=id.x;float3 p=source[i].rgb;
 if(look==6){
  p=lin(p);
  p=enc(mul(float3x3(.8225929,.177534,0,.0331995,.9667835,0,.0170853,.0723957,.9103015),p));
 }else{
  float style=look;
  if(style>=10){p=enc(lin(p)*gain);style-=10;}else p*=gain;
  p=sat((p-.5)*con+.5,saturation);
  if(style==1)p=sat(.76*p+.24*mul(float3x3(.393,.769,.189,.349,.686,.168,.272,.534,.131),p),1.16)*1.04;
  if(style==2){
   float y=dot(p,float3(.213,.715,.072));
   p=(sat(y+.9781476*(p-y)+.2079117*float3(p.b-y,dot(p,float3(.143,.14,-.283)),y-p.r),.8)-.5)*1.1+.5;
  }
  if(style==3)p=(dot(p,float3(.2126,.7152,.0722))-.5)*1.17+.5;
  if(style==4)p=sat(((p-.5)*.85+.5)*1.09,.82);
  if(style==5)p=sat((p-.5)*1.13+.5,1.27);
 }
 dest[i]=float4(saturate(p),1);
})";
// Immutable bytecode shared by all devices for the lifetime of the process.
// Use Win32 synchronization, including when built without a C++ runtime.
static INIT_ONCE shader_once=INIT_ONCE_STATIC_INIT;
static ID3DBlob* shader_code=nullptr;
static BOOL CALLBACK compile_compute(PINIT_ONCE, PVOID, PVOID*){
    return SUCCEEDED(D3DCompile(shader,sizeof(shader)-1,nullptr,nullptr,nullptr,
        "main","cs_5_0",D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&shader_code,nullptr));
}
extern "C" bool ga_compute(const unsigned short* in,unsigned short* out,unsigned count,const float* params){
    ComPtr<ID3D11Device> d;ComPtr<ID3D11DeviceContext> c;
    if(!device(&d,&c))return false;
    if(!InitOnceExecuteOnce(&shader_once,compile_compute,nullptr,nullptr))return false;
    auto code=shader_code;
    ComPtr<ID3D11ComputeShader> cs;
    CHECK(d->CreateComputeShader(code->GetBufferPointer(),code->GetBufferSize(),nullptr,&cs));
    const UINT tile=512*512;
    ComPtr<ID3D11Buffer> src,dst,read,constants;
    D3D11_BUFFER_DESC b={16,D3D11_USAGE_DEFAULT,D3D11_BIND_CONSTANT_BUFFER,0,0,0};
    D3D11_SUBRESOURCE_DATA init={params,0,0};
    CHECK(d->CreateBuffer(&b,&init,&constants));
    b={tile*16,D3D11_USAGE_DYNAMIC,D3D11_BIND_SHADER_RESOURCE,D3D11_CPU_ACCESS_WRITE,D3D11_RESOURCE_MISC_BUFFER_STRUCTURED,16};
    CHECK(d->CreateBuffer(&b,nullptr,&src));
    b.Usage=D3D11_USAGE_DEFAULT;b.BindFlags=D3D11_BIND_UNORDERED_ACCESS;b.CPUAccessFlags=0;
    CHECK(d->CreateBuffer(&b,nullptr,&dst));
    b={tile*16,D3D11_USAGE_STAGING,0,D3D11_CPU_ACCESS_READ,0,0};
    CHECK(d->CreateBuffer(&b,nullptr,&read));
    ComPtr<ID3D11ShaderResourceView> srv;
    ComPtr<ID3D11UnorderedAccessView> uav;
    CHECK(d->CreateShaderResourceView(src.Get(),nullptr,&srv));
    CHECK(d->CreateUnorderedAccessView(dst.Get(),nullptr,&uav));
    c->CSSetShader(cs.Get(),nullptr,0);
    c->CSSetConstantBuffers(0,1,constants.GetAddressOf());
    c->CSSetShaderResources(0,1,srv.GetAddressOf());
    c->CSSetUnorderedAccessViews(0,1,uav.GetAddressOf(),nullptr);
    while(count){
        UINT n=count<tile?count:tile;
        D3D11_MAPPED_SUBRESOURCE m;
        CHECK(c->Map(src.Get(),0,D3D11_MAP_WRITE_DISCARD,0,&m));
        auto p=(float*)m.pData;
        for(UINT i=0;i<n;i++)for(int j=0;j<3;j++)p[4*i+j]=*in++/65535.f;
        c->Unmap(src.Get(),0);
        c->Dispatch((n+255)/256,1,1);
        c->CopyResource(read.Get(),dst.Get());
        CHECK(c->Map(read.Get(),0,D3D11_MAP_READ,0,&m));
        p=(float*)m.pData;
        for(UINT i=0;i<n;i++)for(int j=0;j<3;j++)*out++=(unsigned short)(p[4*i+j]*65535.f+.5f);
        c->Unmap(read.Get(),0);
        count-=n;
    }
    return true;
}
static void* volatile galleryWindow=nullptr;
static MONITORINFOEXW monitor(){
    MONITORINFOEXW info={};info.cbSize=sizeof(info);
    GetMonitorInfoW(MonitorFromWindow((HWND)InterlockedCompareExchangePointer(&galleryWindow,nullptr,nullptr),MONITOR_DEFAULTTOPRIMARY),&info);
    return info;
}
extern "C" bool ga_profile(HWND window,WCHAR* path){
    InterlockedExchangePointer(&galleryWindow,window);
    auto info=monitor();
    HDC dc=CreateDCW(L"DISPLAY",info.szDevice,nullptr,nullptr);
    if(!dc)return false;
    DWORD size=1024;
    BOOL ok=GetICMProfileW(dc,&size,path);
    DeleteDC(dc);
    return !!ok;
}
extern "C" bool ga_icc(const BYTE* profile,DWORD length,BYTE* src,BYTE* dst,DWORD w,DWORD h){
    auto info=monitor();
    HDC dc=CreateDCW(L"DISPLAY",info.szDevice,nullptr,nullptr);
    if(!dc)return false;
    WCHAR path[1024];DWORD size=1024;
    BOOL ok=GetICMProfileW(dc,&size,path);
    DeleteDC(dc);
    if(!ok)return false;
    PROFILE a={PROFILE_MEMBUFFER,(void*)profile,length},b={PROFILE_FILENAME,path,(DWORD)((lstrlenW(path)+1)*sizeof(WCHAR))};
    HPROFILE profiles[]={OpenColorProfileW(&a,PROFILE_READ,FILE_SHARE_READ,OPEN_EXISTING),OpenColorProfileW(&b,PROFILE_READ,FILE_SHARE_READ,OPEN_EXISTING)};
    DWORD intent=INTENT_RELATIVE_COLORIMETRIC;
    auto transform=profiles[0]&&profiles[1]?CreateMultiProfileTransform(profiles,2,&intent,1,BEST_MODE,0):nullptr;
    ok=transform && TranslateBitmapBits(transform,src,BM_xRGBQUADS,w,h,w*4,dst,BM_xRGBQUADS,w*4,nullptr,0);
    if(transform)DeleteColorTransform(transform);
    for(auto p:profiles)if(p)CloseColorProfile(p);
    return !!ok;
}
// Separate borderless proof window keeps GPUI's SDR swap chain untouched.
static bool present(HWND hwnd, const unsigned short* data,UINT w,UINT h){
    ComPtr<ID3D11Device> device11;ComPtr<ID3D11DeviceContext> ctx;
    if(!device(&device11,&ctx))return false;
    ComPtr<IDXGIDevice> dx;ComPtr<IDXGIAdapter> adapter;ComPtr<IDXGIFactory2> factory;
    CHECK(device11.As(&dx));CHECK(dx->GetAdapter(&adapter));
    CHECK(adapter->GetParent(IID_PPV_ARGS(&factory)));
    DXGI_SWAP_CHAIN_DESC1 desc={};
    desc.Width=w;desc.Height=h;desc.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
    desc.SampleDesc.Count=1;desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.BufferCount=2;desc.Scaling=DXGI_SCALING_STRETCH;desc.SwapEffect=DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
    ComPtr<IDXGISwapChain1> chain;
    CHECK(factory->CreateSwapChainForHwnd(device11.Get(),hwnd,&desc,nullptr,nullptr,&chain));
    ComPtr<IDXGISwapChain3> swap;CHECK(chain.As(&swap));
    ComPtr<IDXGIOutput> output;ComPtr<IDXGIOutput6> out6;
    CHECK(swap->GetContainingOutput(&output));CHECK(output.As(&out6));
    DXGI_OUTPUT_DESC1 info;CHECK(out6->GetDesc1(&info));
    if(info.ColorSpace!=DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020)return false;
    CHECK(swap->SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709));
    ComPtr<ID3D11Texture2D> back;CHECK(swap->GetBuffer(0,IID_PPV_ARGS(&back)));
    ctx->UpdateSubresource(back.Get(),0,nullptr,data,w*8,0);
    CHECK(swap->Present(1,0));
    ShowWindow(hwnd,SW_SHOW);
    MSG msg;
    while(GetMessageW(&msg,nullptr,0,0)>0){
        if(msg.message==WM_KEYDOWN||msg.message==WM_LBUTTONDOWN||msg.message==WM_CLOSE)break;
        TranslateMessage(&msg);DispatchMessageW(&msg);
        if(!IsWindow(hwnd))break;
    }
    return true;
}
extern "C" bool ga_hdr(const unsigned short* data, UINT w,UINT h){
    auto rect=monitor().rcMonitor;
    int width=rect.right-rect.left,height=rect.bottom-rect.top;
    if((long long)width*h>(long long)height*w)width=height*w/h;
    else height=width*h/w;
    HWND hwnd=CreateWindowExW(WS_EX_APPWINDOW,L"STATIC",L"GalleryAI HDR",WS_POPUP|SS_NOTIFY,
        (rect.left+rect.right-width)/2,(rect.top+rect.bottom-height)/2,width,height,nullptr,nullptr,GetModuleHandleW(nullptr),nullptr);
    if(!hwnd)return false;
    bool ok=present(hwnd,data,w,h);DestroyWindow(hwnd);return ok;
}

// Windows Advanced Color reports reference white in thousandths of 80 nits.
// Query the actual output containing GalleryAI, including secondary adapters.
extern "C" void ga_luminance(float* white,float* peak){
    const auto mon=monitor();
    UINT32 np=0,nm=0;
    if(GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS,&np,&nm)==ERROR_SUCCESS &&
       np>0 && np<=256 && nm>0 && nm<=1024){
        auto paths=(DISPLAYCONFIG_PATH_INFO*)HeapAlloc(GetProcessHeap(),0,np*sizeof(DISPLAYCONFIG_PATH_INFO));
        auto modes=(DISPLAYCONFIG_MODE_INFO*)HeapAlloc(GetProcessHeap(),0,nm*sizeof(DISPLAYCONFIG_MODE_INFO));
        if(paths && modes && QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS,&np,paths,&nm,modes,nullptr)==ERROR_SUCCESS){
            for(UINT i=0;i<np;++i){
                const auto& p=paths[i];
                DISPLAYCONFIG_SOURCE_DEVICE_NAME name={};
                name.header={DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,sizeof(name),p.sourceInfo.adapterId,p.sourceInfo.id};
                if(DisplayConfigGetDeviceInfo(&name.header)!=ERROR_SUCCESS ||
                   lstrcmpiW(name.viewGdiDeviceName,mon.szDevice)!=0)continue;
                DISPLAYCONFIG_SDR_WHITE_LEVEL level={};
                level.header={DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,sizeof(level),p.targetInfo.adapterId,p.targetInfo.id};
                if(DisplayConfigGetDeviceInfo(&level.header)==ERROR_SUCCESS && level.SDRWhiteLevel>=1000 && level.SDRWhiteLevel<=12500)
                    *white=level.SDRWhiteLevel*0.08f;
                break;
            }
        }
        if(paths)HeapFree(GetProcessHeap(),0,paths);
        if(modes)HeapFree(GetProcessHeap(),0,modes);
    }
    ComPtr<IDXGIFactory1> factory;
    if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))return;
    for(UINT i=0;;++i){
        ComPtr<IDXGIAdapter1> adapter;
        if(FAILED(factory->EnumAdapters1(i,&adapter)))break;
        for(UINT j=0;;++j){
            ComPtr<IDXGIOutput> out;ComPtr<IDXGIOutput6> out6;
            if(FAILED(adapter->EnumOutputs(j,&out)))break;
            DXGI_OUTPUT_DESC1 desc={};
            if(SUCCEEDED(out.As(&out6)) && SUCCEEDED(out6->GetDesc1(&desc)) &&
               lstrcmpiW(desc.DeviceName,mon.szDevice)==0){
                if(desc.MaxLuminance>=80.f && desc.MaxLuminance<=10000.f)*peak=desc.MaxLuminance;
                return;
            }
        }
    }
}
