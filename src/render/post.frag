#version 330 core
in vec2 uv;
out vec4 frag;
uniform sampler2D frame, bloom;
uniform int pass;
uniform vec2 pixel;
float luma(vec3 x){return dot(x,vec3(.2126,.7152,.0722));}
void main(){
    if(pass==1){
        // Extract bright areas and diffuse horizontally at quarter resolution.
        vec3 c=vec3(0.);
        for(int i=-2;i<=2;++i){
            vec2 d=vec2(float(i)*3.2,0.);
            vec3 t=texture(frame,uv+pixel*(d+vec2(.9,1.))).rgb;
            vec3 u=texture(frame,uv+pixel*(d-vec2(.9,1.))).rgb;
            c+=(max(t-.52,0.)+max(u-.52,0.))/(1.+float(i*i)*.55);
        }
        frag=vec4(c*.17,1.);return;
    }
    if(pass==3){
        vec2 d=vec2(0.,pixel.y*5.2);
        vec3 c=texture(frame,uv).rgb*.32;
        c+=(texture(frame,uv+d).rgb+texture(frame,uv-d).rgb)*.24;
        c+=(texture(frame,uv+d*2.).rgb+texture(frame,uv-d*2.).rgb)*.10;
        frag=vec4(c,1.);return;
    }
    vec3 center=texture(frame,uv).rgb;
    float lum=luma(center);
    vec2 grad=vec2(dFdx(lum),dFdy(lum));
    if(dot(grad,grad)>.008){
        vec2 dir=normalize(vec2(-grad.y,grad.x))*pixel*.60;
        center=mix(center,.5*(texture(frame,uv+dir).rgb+texture(frame,uv-dir).rgb),.65);
    }
    if(pass==0)center+=texture(bloom,uv).rgb*.49;
    vec2 d=(uv-.5)*1.44;
    center*=1.-.37*dot(d,d);
    center=max(vec3(0.),center-.009);
    vec3 mapped=(center*(2.51*center+.03))/(center*(2.43*center+.59)+.14);
    frag=vec4(pow(clamp(mapped,0.,1.),vec3(.4545)),1.);
}
