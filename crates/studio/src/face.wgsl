struct U { size: vec2<f32>, time: f32, yaw: f32, weights: vec4f, extra:vec4f, rest:vec4f, gaze: vec2<f32>, pad: vec2<f32>, eyes:vec4f, style:vec4f, theme:vec4f };
@group(0) @binding(0) var<uniform> u: U;
struct Out { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i:u32)->Out {
 var p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.)); var o:Out;
 o.pos=vec4(p[i],0.,1.); o.uv=p[i]; return o;
}
fn rot(p:vec2f,a:f32)->vec2f {
 return vec2f(p.x*cos(a)-p.y*sin(a),p.x*sin(a)+p.y*cos(a));
}
fn field(p:vec2f)->f32 {return exp(-dot(p,p));}

@fragment fn fs(i:Out)->@location(0) vec4f {
 let w=u.weights;
 let a=u.extra; // unsure, delighted, startled, angry
 let b=u.rest; // deflated, bored, sleeping, sad
 let calm=max(0.,1.-dot(w+a+b,vec4f(1.)));
 let slump=b.x+0.5*b.y+0.55*b.z+0.36*b.w;
 let spikes=(a.z+0.56*a.w)*(1.-u.pad.x);
 let h=min(u.size.y*0.624,u.size.x*0.94);
 let px=1./h;
 let q=i.uv*u.size*0.5/h;
 let breath=0.006*sin(u.time*1.22);
 let roll=0.11*a.x-0.12*b.z-0.08*b.w+-0.14*w.z+0.06*w.w+0.015*sin(u.time*0.84);
 let head=rot(q-vec2f(0.,breath-0.22),-roll)-vec2f(0.,0.30);
 // Taper the lower half around the projected ellipsoid.
 let crown=smoothstep(0.33,0.49,head.y)*spikes*0.071*pow(0.5+0.5*cos(head.x*102.),3.);
 let p=vec2f(head.x,(head.y+0.075*slump-crown)/(1.-0.09*slump+0.04*a.z));
 let r=0.367*(1.+0.27*p.y-0.20*p.y*p.y);
 let v=p/vec2f(r,0.50);
 let d=length(v);
 let z=sqrt(max(0.,1.-dot(v,v)));
 let angle=-0.19*a.x+u.yaw*(1.-b.z)+0.19*w.z+0.33*w.w;
 let side=rot(vec2f(v.x,z),angle);
 let local=rot(vec2f(v.y,side.y),u.gaze.y*0.16*(1.-b.z)-slump*0.22+0.13*w.w);
 let n=vec3f(side.x,local.x,local.y);
 let stem=0.19+0.035*pow(abs(q.y+0.33)*4.,2.);
 let neck=max(abs(q.x)-stem,abs(q.y+0.38-breath)-0.195);
 let on_head=d<1.;
 let s=select(vec2f(q.x/0.24,-1.1),n.xy,on_head);
 let wave=0.12*sin(u.time*0.69+s.y*2.);
 let f=s+vec2f(wave,0.08*cos(u.time*0.75+s.x*2.));
 // Art-directed linear-light pigments, independently weighted during retargets.
 let base=calm*vec3f(0.36,0.62,0.008)+w.x*vec3f(0.99,0.16,0.05)+w.y*vec3f(0.065,0.52,0.99)+w.z*vec3f(0.24,0.25,1.)+w.w*vec3f(0.27,0.04,0.66)
  +a.x*vec3f(0.1940,0.2047,0.4098)
  +a.y*vec3f(1.0000,0.0738,0.5054)
  +a.z*vec3f(0.3066,0.6320,1.0000)
  +a.w*vec3f(1.0000,0.0915,0.0001)
  +b.x*vec3f(0.0582,0.0511,0.1905)
  +b.y*vec3f(0.1669,0.1905,0.1220)
  +b.z*vec3f(0.0528,0.0415,0.3345)
  +b.w*vec3f(0.0316,0.1087,0.2932);
 let top=calm*vec3f(0.85,0.39,0.56)+w.x*vec3f(0.36,0.19,0.85)+w.y*vec3f(0.38,0.91,0.92)+w.z*vec3f(0.71,0.28,0.96)+w.w*vec3f(0.11,0.48,1.)
  +a.x*vec3f(0.5295,0.7445,0.5989)
  +a.y*vec3f(1.0000,0.3889,0.0278)
  +a.z*vec3f(0.6388,0.8592,1.0000)
  +a.w*vec3f(1.0000,0.5174,0.0179)
  +b.x*vec3f(0.2271,0.3204,0.4479)
  +b.y*vec3f(0.5418,0.4045,0.1905)
  +b.z*vec3f(0.3021,0.2271,0.7818)
  +b.w*vec3f(0.1361,0.3297,0.4479);
 let bottom=calm*vec3f(0.15,1.,0.005)+w.x*vec3f(1.,0.75,0.025)+w.y*vec3f(0.75,1.,0.045)+w.z*vec3f(0.54,1.,0.03)+w.w*vec3f(0.99,0.09,0.53)
  +a.x*vec3f(0.7969,0.6941,0.2888)
  +a.y*vec3f(1.0000,0.7083,0.0278)
  +a.z*vec3f(1.0000,0.8751,0.3250)
  +a.w*vec3f(0.6320,0.0001,0.1304)
  +b.x*vec3f(0.0478,0.2674,0.2310)
  +b.y*vec3f(0.7012,0.5114,0.1940)
  +b.z*vec3f(0.8671,0.3993,0.6941)
  +b.w*vec3f(0.0127,0.2716,0.3297);
 var c=mix(base,top,field((f-vec2f(-0.68,0.58))*vec2f(1.22,1.04)));
 c=mix(c,vec3f(0.01,0.89,1.),w.z*field((f-vec2f(0.,-0.24))*1.65));
 c=mix(c,bottom,smoothstep(0.17-0.72*w.z,1.03,-f.y-0.62*w.z*abs(f.x)-0.46*w.w*f.x));
 // Palette overlays retain the original sculpt and expression controls.
 let frost=mix(vec3f(0.012,0.33,0.72),vec3f(0.15,0.95,1.),field((f-vec2f(-0.4,0.4))*1.2));
 let gold=vec3f(1.,0.65,0.19);
 let cool=mix(frost,gold,0.85*smoothstep(0.46,1.24,-f.y+0.3*f.x));
 let ember=vec3f(1.,0.075,0.008);
 let iron=vec3f(0.023,0.028,0.047)+vec3f(0.14,0.16,0.21)*field((f-vec2f(-0.52,0.68))*1.65);
 let hot=iron+ember*(0.52*field((f-vec2f(0.52,-0.68))*1.82)+0.18*smoothstep(0.58,1.,-s.y));
 c=c*max(0.,1.-u.theme.x-u.theme.y)+cool*u.theme.x+hot*u.theme.y;
 let light=select(0.6+0.22*s.x,0.78+0.21*z+0.09*v.y,on_head);
 let neckShade=0.72+0.27*sqrt(max(0.,1.-pow(abs(q.x/stem),2.)))-0.23*smoothstep(-0.57,-0.38,q.y);
 c*=light*select(neckShade,1.,on_head);
 c=mix(vec3f(dot(c,vec3f(0.21,0.72,0.07))),c,u.style.x)*u.style.y;
 let rim=select(0.12,0.42*pow(1.-z,2.)+0.07*(1.-z),on_head);
 c=mix(c,mix(vec3f(1.),vec3f(0.4,0.43,0.49),u.theme.y),rim);
 // Locally attached spherical screen, suppress undersampled cells at grazing angles.
 let uv=vec2f(atan2(n.x,max(n.z,0.001))*25.,asin(clamp(n.y,-1.,1.))*31.);
 let grid=select(vec2f(q.x*76.,q.y*76.),uv,on_head)*u.eyes.w;
 let aa=max(fwidth(grid.x),fwidth(grid.y));
 let cell=fract(grid+vec2f(0.5*floor(grid.y),0.))-0.5;
 let region=select(0.7,smoothstep(0.13,0.94,abs(n.x)*0.76-n.y*0.58+0.64*(w.x+w.y)*n.y),on_head);
 let dots=1.-smoothstep(0.23-aa*0.4,0.23+aa*0.4+0.01,length(cell));
 c=mix(c,mix(vec3f(1.),ember,u.theme.y),dots*region*0.55*(1.-smoothstep(0.42,1.,aa)));
 // Both lids and the halo use the same curved local eye coordinates.
 let x=n.x-0.046*u.gaze.x*(1.-b.z);
 let t=u.time%4.7;
 let blink=max(b.z,smoothstep(3.93,4.,t)*(1.-smoothstep(4.,4.11,t)));
 let eye=vec2f(abs(x)-0.398,n.y+0.04-0.04*u.gaze.y);
 let rad=vec2f(0.154+0.029*w.x-0.024*w.w,0.136+0.064*w.y+0.041*w.z*sign(x)-0.027*w.w);
 let scale=1.+0.25*a.z-0.22*b.x+0.09*a.y;
 let raw=eye/(rad*scale*u.eyes.x);
 let e=vec2f(raw.x,raw.y*(1.+0.38*u.theme.y)-0.23*raw.x*u.theme.y+raw.x*(0.54*b.w-0.48*a.w+0.15*a.x*sign(x))+u.eyes.y*raw.x*raw.x);
 let lid=mix(1.,0.105+0.085*b.z,blink);
 let arc=(0.23-0.50*b.z)*e.x*e.x;
 let outline=max(length(vec2f(e.x,(e.y+blink*arc)/lid))-1.,-e.y-1.3+(w.x+a.y)*(1.24+0.31*e.x)-blink);
 let cut=1.4-1.45*b.y-1.57*b.x-1.22*a.w-1.32*b.w-a.x*(1.08+0.21*sign(x));
 let dist=max(outline,e.y-cut-blink);
 let cover=(1.-smoothstep(-px*12.,px*12.,dist*lid))*smoothstep(0.05,0.26,n.z);
 let halo=field(e*0.55)*(1.-0.82*blink)*smoothstep(0.,0.4,n.z);
 c=mix(c,mix(vec3f(1.),ember,u.theme.y),select(0.,clamp((0.54+0.30*u.pad.y)*halo*u.eyes.z,0.,1.),on_head));
 c=mix(c,mix(vec3f(1.),vec3f(1.,0.68,0.40),u.theme.y),select(0.,cover,on_head));
 c+=0.105*u.pad.y*vec3f(1.,0.66,0.42);
 let mask=1.-smoothstep(-px,px,min((d-1.)*0.4,neck));
 return vec4f(mix(vec3f(0.995),c,mask),1.);
}
