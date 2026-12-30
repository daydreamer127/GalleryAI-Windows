// Generate the GPUI catalog from standalone native definitions.
import {readFileSync,writeFileSync} from 'node:fs';
const {engines,filters,prints}=JSON.parse(readFileSync(new URL('./data/film.json',import.meta.url)));
function options(id,f) {
  const list = [];
  if (id === "jtl") return list;
  function range(k, t, min, max, step = 1, d = 0) {
    list.push({ k, t, min, max, step, d });
  }
  function choice(k, t, items, d) {
    list.push({
      k,
      t,
      items: Array.isArray(items)
        ? Object.fromEntries(items.map((i) => [i, i]))
        : items,
      d,
    });
  }
  function toggle(k, t, d = false) {
    list.push({ k, t, toggle: true, d });
  }
  range("ev", "显影曝光 EV", -4, 4, 0.1);
  if (id === "fotufilm") {
    choice(
      "f_med",
      "输出介质",
      {
        print: "相纸印放",
        "digital-reference": "数字参考",
        ...(!f.positive ? { negative: "负片" } : {}),
      },
      "print",
    );
    choice("f_ps", "相纸 / 拷贝片", prints, "");
    choice("f_sty", "显影风格", { 0: "参考", 1: "调色" }, 0);
    range("f_grd", "反差级别", 0, 5, 0.1, 2);
    if (f.pushes?.length) choice("f_push", "迫冲档位", [0, ...f.pushes], 0);
    range("f_exp", "过期年数", 0, 40);
    choice("f_flt", "拍摄滤镜", filters, "");
    choice(
      "f_shu",
      "长曝补偿 · 秒",
      [0, 1, 2, 4, 8, 15, 30, 60, 120, 300, 600],
      0,
    );
    if (f.dir) range("f_dir", "层间抑制", 0, 3, 0.05, 1);
    range("f_blc", "留银", 0, 1, 0.01);
    choice(
      "f_vk",
      "观察光源 K",
      { 0: "默认", 2856: 2856, 5003: 5003, 6504: 6504 },
      0,
    );
    range("f_cpf", "相机预闪", 0, 0.25, 0.005);
    range("f_ppf", "印放预闪", 0, 0.2, 0.005);
    toggle("f_pf", "启用印放滤色");
    range("f_mg", "品红", 0.1, 0.7, 0.01, 0.4);
    range("f_yl", "黄色", 0.2, 0.8, 0.01, 0.5);
    for (const [i, t] of Object.entries({ r: "红", g: "绿", b: "蓝" }))
      range("f_pl" + i, "印片光 · " + t, 1, 50, 1, 25);
    if (!f.positive) toggle("f_scn", "负片扫描");
    range("f_shd", "暗部细节", 0, 1, 0.01);
    range("f_hid", "高光细节", 0, 1, 0.01);
    toggle("f_grn", "胶片颗粒", true);
    toggle("f_hal", "光晕", true);
    choice("f_frm", "画幅", ["half", "135", "645", "6x6", "6x7", "4x5"], "135");
    choice(
      "f_lb",
      "增光",
      { off: "关闭", gentle: "轻柔", moderate: "适中", bold: "强烈" },
      "moderate",
    );
    range("f_gs", "颗粒种子", 0, 9999);
  } else if (id === "fuji_x100vi") {
    choice("dr", "动态范围", [100, 200], 100);
    range("hl", "高光", -2, 4, 0.5);
    range("sh", "阴影", -2, 4, 0.5);
    range("c", "色彩", -4, 4);
    range("wbr", "白平衡 · 红", -9, 9);
    range("wbb", "白平衡 · 蓝", -9, 9);
    range("cce", "彩色正片效果", 0, 2);
    range("fxb", "蓝色正片效果", 0, 2);
  } else if (id.startsWith("oppo")) {
    range("o_lmt", "色彩模式 · −1 自动", -1, 5, 1, -1);
    range("o_lux", "照度指数", 0, 1000, 1, 200);
    for (const [k, t] of Object.entries({
      tone: "影调",
      sat: "饱和",
      warm: "冷暖",
      tint: "色调",
    }))
      range("o_" + k, t, -100, 100);
  } else if (id.startsWith("leica_m")) {
    const n = id === "leica_m10r" ? 1 : 2;
    range("contrast", "对比度", -n, n);
    range("saturation", "饱和度", -n, n);
    toggle("mono", "黑白");
    if (id === "leica_m9" || id === "leica_m240p")
      choice(
        "enh",
        "增强",
        {
          off: "关闭",
          soft: "柔和",
          ...(id === "leica_m9" ? { range: "范围" } : { gamut: "色域" }),
        },
        "off",
      );
  } else if (id.startsWith("hassel")) {
    range("wbt", "色温偏移 K", -800, 800, 10);
    range("wbn", "色调偏移", -50, 50);
  }
  if (/^(leica_m|hassel)/.test(id))
    choice(
      "wb",
      "白平衡",
      {
        camera: "拍摄时",
        ...(id.startsWith("leica_m") ? { auto: "自动" } : {}),
        "2856K": "2856 K",
        "4000K": "4000 K",
        "5200K": "5200 K",
        "6500K": "6500 K",
        "7500K": "7500 K",
      },
      "camera",
    );
  return list;
}
const catalog={};
for(const [engine,model] of Object.entries(engines)){
 const groups=[];
 catalog[engine]={styles:[],groups};
 for(const style of model.looks){
  const list=options(engine,style);
  if(engine==='jtl'){
   const slider=(k,t,min,max,d=0,step=1)=>({k,t,min,max,d,step});
   list.push(
    {k:'auto_ev',t:'自动曝光',toggle:true,d:true},
    slider('ev','曝光补偿 EV',-3,3,0,0.01),
    slider('strength',style.id==='vivid'?'风格强度':'光谱重打光',0,100,100),
    slider('shoulder','高光压缩',0,100),slider('chroma','降彩噪',0,100,30),
    slider('brightness','亮度',-100,100),slider('contrast','对比度',-95,200),
    slider('vibrance','自然饱和度',-100,100),slider('saturation','最终饱和度',-100,100),
    slider('grain','M9 颗粒 %',0,140,style.id==='vivid'?100:0),
    {k:'grain_iso',t:'颗粒 ISO',items:Object.fromEntries([0,80,160,200,250,320,400,500,640,800,1000,1250,1600,2000,2500].map(n=>[n,n||'跟随拍摄 ISO'])),d:'0'},
    {k:'preview_edge',t:'预览长边',items:{512:'快速 · 512',1024:'均衡 · 1024',1600:'精细 · 1600'},d:'1600'}
   );
  }else{
   const z8=engine==='nikonz8';
   if(z8) list.splice(0,list.length,{k:'ev',t:'曝光 EV',min:-4,max:4,step:0.1,d:0},{k:'np3',t:'同名 NP3 配方',d:false,toggle:true});
   list.unshift(
    {k:'backend',t:'AnyCam 显影',items:{auto:'自动 GPU 优先',cuda:'AnyCam CUDA',cpu:'AnyCam CPU'},d:'auto'},
    {k:'adaptive',t:'自适应 RAW 降噪',items:{off:'关闭',low:'低',medium:'中',high:'强'},d:'off'},
    {k:'bokeh',t:'物理景深',items:{off:'关闭',clean:'圆盘',creamy:'奶油',soap:'泡泡',nisen:'二线',cateye:'猫眼',onion:'洋葱圈',blades:'七叶',summilux:'Summilux',swirl:'旋焦',soft:'柔焦',stf:'STF'},d:'off'},
    {k:'boost',t:'景深 · 点光源增强',items:{off:'关闭',gentle:'保守',moderate:'适中',bold:'强烈'},d:'off'},
    {k:'lens',t:'焦距 mm',items:{35:'35',50:'50',85:'85',135:'135'},d:'50'},
    {k:'fnum',t:'光圈 F',min:0.7,max:22,step:0.1,d:2.8},
    {k:'focus',t:'对焦距离 m · 0 自动',min:0,max:100,step:0.1,d:0},
    {k:'depth',t:'深度模型',items:{s:'S',b:'B',l:'L',h:'H+'},d:'s'});
   if(!z8) list.push({k:'noise',t:'色度降噪',min:0,max:3,step:1,d:0},{k:'edge',t:'保边降噪',toggle:true,d:false});
   if(engine.startsWith('oppo'))list.push({k:'kernel',t:'平滑内核',items:{0:'方框',1:'高斯'},d:0});
  }
  if(engine==='arri_logc3') list.unshift({k:'arri_display',t:'显示变换',items:{classic:'Classic · Rec.709',natural:'P3 Natural · SDR',hdr:'P3 HDR · Ultra HDR'},d:'classic'});
  for(const option of list){
   if(option.items)option.items=Object.entries(option.items).map(([key,label])=>[key,String(label)]);
  }
  let index=groups.findIndex(group=>JSON.stringify(group)===JSON.stringify(list));
  if(index<0)index=groups.push(list)-1;
  catalog[engine].styles.push(index);
 }
}
writeFileSync(new URL('./controls.json',import.meta.url),JSON.stringify(catalog));
