#version 330 core
layout(location=0) in vec3 position;
layout(location=1) in vec3 normal;
layout(location=2) in vec3 tint;
layout(location=3) in float kind;
uniform mat4 vp;
uniform vec3 offset;
uniform float travel;
uniform vec2 spin;
uniform bool arena;
uniform bool mirror;
out vec3 world, norm, color, track;
flat out int mat;
void main(){
    vec3 pos=position;
    vec3 localNormal=normal;
    if(kind>=10.){
        vec2 hub=vec2(.34,kind>=20.?-.584:.426);
        mat2 rotation=mat2(spin.x,-spin.y,spin.y,spin.x);
        pos.yz=rotation*(pos.yz-hub)+hub;
        localNormal.yz=rotation*normal.yz;
    }
    pos+=offset;
    if(arena)pos.z+=mod(travel,12.);
    track=pos;
    track.z-=mod(travel,1200.);
    float a=pos.z/48.;
    float s=sin(a), c=cos(a);
    world=vec3(48.-(48.-pos.x)*c,pos.y,(48.-pos.x)*s);
    norm=vec3(c*localNormal.x+s*localNormal.z,localNormal.y,c*localNormal.z-s*localNormal.x);
    color=tint;mat=int(kind)%10;
    vec3 renderPos=world;
    if(mirror)renderPos.y=-renderPos.y;
    gl_Position=(mirror && mat==4)?vec4(0.,0.,-2.,1.):vp*vec4(renderPos,1.);
}
