import * as pc from 'playcanvas'
export function terrain(layer: number) {
  const mat = new pc.ShaderMaterial({
    uniqueName: 'Strata' + layer,
    attributes: {
      aPosition: pc.SEMANTIC_POSITION,
      aTile: pc.SEMANTIC_TEXCOORD0,
      aData: pc.SEMANTIC_COLOR,
    },
    vertexGLSL: `
 attribute vec3 aPosition;
 attribute vec2 aTile;
 attribute vec4 aData;
 uniform mat4 matrix_model;
 uniform mat4 matrix_viewProjection;
 uniform float clock;
 uniform float sun;
 varying vec3 world;
 varying vec2 uv;
 varying vec2 tile;
 varying vec3 shade;
 void main(void){
 vec4 d=floor(aData+0.5);
 float n=mod(d.x,64.0);
 float ao=floor(d.x/64.0);
 vec4 w=matrix_model*vec4(aPosition,1.);
 world=w.xyz;
 if(d.w>0.5)w.y+=sin(clock*2.0+w.x+w.z)*0.024;
 gl_Position=matrix_viewProjection*w;
 tile=aTile;
 uv=n<1.5?world.xz:vec2(n<3.5?world.z:world.x,-world.y);
 float light=max(floor(d.y/16.)*sun,mod(d.y,16.))/15.;
 float directional=n<0.5?1.:n<1.5?.61:n<3.5?.79:.9;
 float occ=ao<2.5?.45+ao*.2:1.;
 vec3 biome=d.z==6.?vec3(.58,.82,.69):d.z==4.?vec3(.77,.96,1.):d.z==2.?vec3(.75,1.,.78):vec3(1.);
 shade=biome*occ*directional*(.14+.86*pow(light,1.8));
 }`,
    fragmentGLSL: `
 varying vec3 world;
 varying vec2 uv;
 varying vec2 tile;
 varying vec3 shade;
 uniform sampler2D atlas;
 uniform vec3 view_position;
 uniform vec3 sky;
 uniform float rangeFog;
 uniform float hand;
 uniform float mode;
 uniform vec4 target;
 void main(void){
 vec2 st=tile+clamp(fract(uv),.002,.998)/16.;
 vec4 tex=texture2D(atlas,st);
 ${layer === 1 ? 'if(tex.a<.5) discard;' : ''}
 float dist=distance(view_position,world);
 vec3 color=tex.rgb*max(shade,vec3(1.,.76,.47)*hand*pow(max(1.-dist/11.,0.),2.));
 if(all(lessThanEqual(abs(world-target.xyz-.5),vec3(.5001)))){
 vec2 local=fract(uv);
 if(min(min(local.x,local.y),1.-max(local.x,local.y))<.015)color*=.37;
 vec2 q=floor(local*16.)-7.5;
 float r=length(q);
 float a=atan(q.y,q.x);
 float crack=abs(sin(a*3.+sin(r*2.)*.48));
 if(target.w>0.&&r<ceil(target.w*10.)&&crack<.31)color*=.19;
 }
 if(mode>0.5&&mode<1.5)color=pow(color,vec3(.9))*vec3(1.12,1.02,.94);
 if(mode>1.5){
 color.r+=.15*(texture2D(atlas,st+vec2(.003,0.)).r-tex.r);
 color*=.89+.11*sin(gl_FragCoord.y*3.14159);
 }
 float fog=1.-exp(-3.*pow(dist/rangeFog,4.));
 gl_FragColor=vec4(mix(color,sky,fog),${layer === 2 ? '0.66' : '1.0'});
 }`,
  })
  if (layer === 2) {
    mat.blendType = pc.BLEND_NORMAL
    mat.depthWrite = false
  }
  if (layer > 0) mat.cull = pc.CULLFACE_NONE
  return mat
}
export function skyMaterial() {
  const sky = new pc.ShaderMaterial({
    uniqueName: 'Daylight',
    attributes: { aPosition: pc.SEMANTIC_POSITION },
    vertexGLSL: `
 attribute vec3 aPosition;
 uniform mat4 matrix_viewProjection;
 uniform mat4 matrix_model;
 varying vec3 direction;
 void main(){
 direction=aPosition;
 vec4 p=matrix_viewProjection*matrix_model*vec4(aPosition,1.);
 gl_Position=p.xyww;
 }`,
    fragmentGLSL: `
 varying vec3 direction;
 uniform vec3 zenith;
 uniform vec3 horizon;
 uniform vec3 sunDir;
 uniform float daylight;
 uniform float seconds;
 void main(){
 vec3 ray=normalize(direction);
 float t=smoothstep(-.04,.52,ray.y);
 vec3 col=mix(horizon,zenith,t);
 float solar=dot(ray,sunDir);
 col+=vec3(1.,.67,.28)*.47*pow(max(solar,0.),46.);
 if(solar>.995)col=vec3(1.,.968,.8);
 if(solar<-.997)col=vec3(.88,.9,1.);
 vec2 cell=floor(ray.xz/max(.04,ray.y)*9.+vec2(seconds*.45,0.));
 float bank=sin(cell.x*.33)+cos(cell.y*.5)+.3*sin(cell.y*1.1-cell.x*.61);
 float cover=step(1.32,bank)*smoothstep(.06,.22,ray.y);
 col=mix(col,vec3(.16,.18,.25)+daylight*vec3(.83,.79,.75),cover*.69);
 if(daylight<.4&&ray.y>0.){
 vec2 pos=floor(ray.xz/(.2+ray.y)*150.);
 float spark=fract(sin(dot(pos,vec2(13.4,75.3)))*951.21);
 col+=vec3(.72)*step(.9982,spark)*(.4-daylight)*2.;
 }
 gl_FragColor=vec4(col,1.);
 }`,
  })
  sky.cull = pc.CULLFACE_FRONT
  sky.depthWrite = false
  sky.depthFunc = pc.FUNC_LESSEQUAL
  return sky
}
