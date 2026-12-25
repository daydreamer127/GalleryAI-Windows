// Generate the native control catalog from the trusted, tracked Vue definitions.
import {readFileSync,writeFileSync} from 'node:fs';
const source=readFileSync('src/FilmPanel.vue','utf8');
const {engines,filters,prints}=JSON.parse(readFileSync('src/film.json'));
const body=source.split('const options = computed(() => {')[1].split('\n});')[0];
const options=new Function('draft','look','filters','prints',body);
const catalog={};
for(const [engine,model] of Object.entries(engines)){
 const groups=[];
 catalog[engine]={styles:[],groups};
 for(const style of model.looks){
  const list=options({value:{engine}},{value:style},filters,prints);
  if(engine!=='jtl'){
   list.push({k:'noise',t:'色度降噪',min:0,max:3,step:1,d:0},{k:'edge',t:'保边降噪',toggle:true,d:false});
   if(engine.startsWith('oppo'))list.push({k:'kernel',t:'平滑内核',items:{0:'方框',1:'高斯'},d:0});
  }
  for(const option of list){
   if(option.items)option.items=Object.entries(option.items).map(([key,label])=>[key,String(label)]);
  }
  let index=groups.findIndex(group=>JSON.stringify(group)===JSON.stringify(list));
  if(index<0)index=groups.push(list)-1;
  catalog[engine].styles.push(index);
 }
}
writeFileSync('native/controls.json',JSON.stringify(catalog));
