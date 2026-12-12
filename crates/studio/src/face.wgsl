struct U { size: vec2<f32>, time: f32, yaw: f32, weights: vec4<f32>, gaze: vec2<f32>, pad: vec2<f32> };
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
 let calm=max(0.,1.-dot(w,vec4f(1.)));
 let h=min(u.size.y*0.624,u.size.x*0.94);
 let px=1./h;
 let q=i.uv*u.size*0.5/h;
 let breath=0.006*sin(u.time*1.22);
 let roll=-0.14*w.z+0.06*w.w+0.015*sin(u.time*0.84);
 let p=rot(q-vec2f(0.,breath-0.22),-roll)-vec2f(0.,0.30);
 // Taper the lower half around the projected ellipsoid.
 let r=0.367*(1.+0.27*p.y-0.20*p.y*p.y);
 let v=p/vec2f(r,0.50);
 let d=length(v);
 let z=sqrt(max(0.,1.-dot(v,v)));
 let angle=u.yaw+0.19*w.z+0.33*w.w;
 let side=rot(vec2f(v.x,z),angle);
 let local=rot(vec2f(v.y,side.y),u.gaze.y*0.16+0.13*w.w);
 let n=vec3f(side.x,local.x,local.y);
 let stem=0.19+0.035*pow(abs(q.y+0.33)*4.,2.);
 let neck=max(abs(q.x)-stem,abs(q.y+0.38-breath)-0.195);
 let on_head=d<1.;
 let s=select(vec2f(q.x/0.24,-1.1),n.xy,on_head);
 let wave=0.12*sin(u.time*0.69+s.y*2.);
 let f=s+vec2f(wave,0.08*cos(u.time*0.75+s.x*2.));
 // Art-directed linear-light pigments, independently weighted during retargets.
 let base=calm*vec3f(0.36,0.62,0.008)+w.x*vec3f(0.99,0.16,0.05)+w.y*vec3f(0.065,0.52,0.99)+w.z*vec3f(0.24,0.25,1.)+w.w*vec3f(0.27,0.04,0.66);
 let top=calm*vec3f(0.85,0.39,0.56)+w.x*vec3f(0.36,0.19,0.85)+w.y*vec3f(0.38,0.91,0.92)+w.z*vec3f(0.71,0.28,0.96)+w.w*vec3f(0.11,0.48,1.);
 let bottom=calm*vec3f(0.15,1.,0.005)+w.x*vec3f(1.,0.75,0.025)+w.y*vec3f(0.75,1.,0.045)+w.z*vec3f(0.54,1.,0.03)+w.w*vec3f(0.99,0.09,0.53);
 var c=mix(base,top,field((f-vec2f(-0.68,0.58))*vec2f(1.22,1.04)));
 c=mix(c,vec3f(0.01,0.89,1.),w.z*field((f-vec2f(0.,-0.24))*1.65));
 c=mix(c,bottom,smoothstep(0.17-0.72*w.z,1.03,-f.y-0.62*w.z*abs(f.x)-0.46*w.w*f.x));
 let light=select(0.6+0.22*s.x,0.78+0.21*z+0.09*v.y,on_head);
 c*=light;
 let rim=select(0.12,0.42*pow(1.-z,2.)+0.07*(1.-z),on_head);
 c=mix(c,vec3f(1.),rim);
 // Locally attached spherical screen, suppress undersampled cells at grazing angles.
 let uv=vec2f(atan2(n.x,max(n.z,0.001))*25.,asin(clamp(n.y,-1.,1.))*31.);
 let grid=select(vec2f(q.x*76.,q.y*76.),uv,on_head);
 let aa=max(fwidth(grid.x),fwidth(grid.y));
 let cell=fract(grid+vec2f(0.5*floor(grid.y),0.))-0.5;
 let region=select(0.7,smoothstep(0.13,0.94,abs(n.x)*0.76-n.y*0.58+0.64*(w.x+w.y)*n.y),on_head);
 let dots=1.-smoothstep(0.23-aa*0.4,0.23+aa*0.4+0.01,length(cell));
 c=mix(c,vec3f(1.),dots*region*0.55*(1.-smoothstep(0.42,1.,aa)));
 // Both lids and the halo use the same curved local eye coordinates.
 let x=n.x-0.046*u.gaze.x;
 let t=u.time%4.7;
 let blink=smoothstep(3.93,4.,t)*(1.-smoothstep(4.,4.11,t));
 let eye=vec2f(abs(x)-0.398,n.y+0.04-0.04*u.gaze.y);
 let rad=vec2f(0.154+0.029*w.x-0.024*w.w,0.136+0.064*w.y+0.041*w.z*sign(x)-0.027*w.w);
 let e=eye/rad;
 let lid=mix(1.,0.105,blink);
 let arc=0.23*e.x*e.x;
 let dist=max(length(vec2f(e.x,(e.y+blink*arc)/lid))-1.,-e.y-1.3+w.x*(1.24+0.31*e.x)-blink);
 let cover=(1.-smoothstep(-px*12.,px*12.,dist*lid))*smoothstep(0.05,0.26,n.z);
 let halo=field(e*0.55)*(1.-0.82*blink)*smoothstep(0.,0.4,n.z);
 c=mix(c,vec3f(1.),select(0.,max(cover,0.54*halo),on_head));
 let mask=1.-smoothstep(-px,px,min((d-1.)*0.4,neck));
 return vec4f(mix(vec3f(0.995),c,mask),1.);
}
