#version 330 core
in vec3 world,norm,color,track;
flat in int mat;
out vec4 frag;
uniform vec3 eye;
uniform float travel,finish;
uniform vec2 size;
uniform vec4 bikes[4];
uniform vec3 teams[4];
uniform sampler2D reflection;
uniform bool reflective;

float hash(vec2 p){
    vec3 p3=fract(p.xyx*vec3(.1031,.1030,.0973));
    p3+=dot(p3,p3.yzx+33.33);
    return fract((p3.x+p3.y)*p3.z);
}
float line(float d,float w){
    float aa=max(fwidth(d)*.65,.0001);
    return 1.-smoothstep(w-aa,w+aa,abs(d));
}
vec3 runway(vec3 view){
    vec2 p=track.xz;
    float z=p.y+mod(travel,1200.);
    float grit=hash(floor(p*vec2(440.,190.)));
    float seams=abs(fract(p.x*3.2)-.5);
    float fleck=hash(floor(p*vec2(180.,2.)));
    float light=pow(.5+.5*cos(.523599*p.y-1.6),5.);
    vec3 base=vec3(.052,.073,.105)*(.64+.15*grit+.18*fleck+.33*light);
    base+=vec3(.04,.06,.12)*pow(1.-view.y,3.);
    base*=1.-.3*line(seams,.006);
    float x=abs(p.x);
    base+=vec3(.5,.7,.85)*line(x-4.20,.024);
    base+=vec3(.12,.27,.39)*line(x-4.36,.018);
    base+=vec3(.29,.43,.57)*line(x-3.85,.012)*step(.3,fract(p.y*.3333));
    float dz=abs(z-finish);
    if(dz<.48)base+=vec3(.86)*max(step(.5,fract((floor(p.x*5.)+floor(dz*5.))*.5)),step(.4,dz));
    float shade=1.;
    float aa=max(fwidth(p.x)*.65,.0001);
    for(int i=0;i<4;i++){
        if(bikes[i].w==0.)continue;
        vec2 d=vec2(p.x-bikes[i].x,z-bikes[i].y);
        if(abs(d.x)>1.24)continue;
        vec2 o=(d-vec2(.11,.08))*vec2(2.5,1.02);
        shade*=1.-.86*exp(-dot(o,o)*1.5);
        vec2 tyre=vec2(d.x,abs(d.y+.075)-.505)*vec2(13.,5.);
        shade*=1.-.94*exp(-dot(tyre,tyre));
        float lane=abs(d.x)-.58;
        base+=teams[i]*(.16*exp(-abs(lane)*12.)+(1.-smoothstep(.009-aa,.009+aa,abs(lane)))*.68);
        float tail=smoothstep(.35,.8,d.y)*exp(-max(0.,d.y-.8)*.30)*bikes[i].z;
        base+=teams[i]*tail*(.45*exp(-abs(d.x)*8.)+2.6*(1.-smoothstep(.012-aa,.012+aa,abs(abs(d.x)-.056))));
        base+=teams[i]*.32*exp(-4.*abs(d.x)-1.9*abs(d.y));
    }
    if(reflective){
        vec2 uv=gl_FragCoord.xy/size;
        uv+=vec2(fleck-.5,grit-.5)*vec2(.001,.004);
        vec2 blur=vec2(.0009,.003);
        vec3 r=texture(reflection,uv).rgb*.5;
        r+=.25*(texture(reflection,uv+blur).rgb+texture(reflection,uv-blur).rgb);
        base+=r*(.09+.28*pow(1.-view.y,4.))*(.91+.09*grit);
    }
    return base*shade;
}
void main(){
    vec3 v=normalize(eye-world);
    vec3 n=normalize(norm);
    if(dot(n,v)<0.)n=-n;
    float dist=length(eye-world);
    vec3 c;
    if(mat==4){

        c=runway(v);
    }else if(mat==5){
        float u=track.z+track.y*.65;
        float glyph=step(.49,fract(u*1.75))*step(2.7,mod(u,12.));
        vec3 brand=mix(vec3(.05,.81,1.),vec3(.56,.19,1.),smoothstep(-1.,1.,sin(track.z*.261799)));
        float band=step(.32,abs(fract(track.y-.26)-.5));
        c=vec3(.012,.024,.059)+brand*(.06+glyph*(1.-band)*.53);
    }else if(mat==6){
        vec2 uv=vec2(track.z*2.35,track.y*4.);
        vec2 id=floor(uv);
        float rnd=hash(id);
        float bulb=(1.-smoothstep(.08,.43,length(fract(uv)-.5)));
        c=vec3(.016,.022,.044)*(.40+rnd);
        c+=mix(vec3(.14,.28,.7),vec3(.62,.36,.83),hash(id.yx))*bulb*(.14+step(.92,rnd)*1.3);
        c+=vec3(2.,2.4,3.)*step(.987,rnd)*bulb;
    }else if(mat==7){
        c=vec3(.12,.23,.47)*(1.3-abs(world.x)*.02);
        c+=vec3(.37,.45,.68)*line(mod(track.z,4.)-2.,.12);
    }else if(mat==2){c=color;}
    else{
        vec3 key=normalize(vec3(.37,.86,-.52));
        vec3 fill=normalize(vec3(-.72,.38,.65));
        float fres=pow(1.-max(0.,dot(n,v)),3.);
        vec3 r=reflect(-v,n);
        float gloss=mat==1 ? .065 : (mat==3 ? 1.4 : .74);
        float spec=pow(max(0.,dot(r,key)),mat==1?18.:72.);
        float strip=pow(max(0.,1.-abs(r.y-.54)),32.)+.52*pow(max(0.,1.-abs(r.y-.12)),42.);
        vec3 diffuse=vec3(.13,.16,.25)+max(0.,dot(key,n))*vec3(1.46,1.52,1.73)+max(0.,dot(n,fill))*vec3(.49,.35,.65);
        c=color*diffuse;
        if(mat==1){
            float weave=hash(floor(gl_FragCoord.xy));
            c*=.93+.11*weave;
            c+=color*.12*pow(1.-abs(n.y),3.);
        }
        c+=gloss*(spec*vec3(2.,2.6,3.)+strip*vec3(.31,.41,.62));
        c+=fres*mix(vec3(.15,.55,1.),vec3(.86,.27,.69),smoothstep(-.8,.8,n.x))*(.28+gloss*.72);
        c*=.54+.46*smoothstep(0.,.45,world.y);
        if(mat==3)c+=vec3(.12,.48,.64)*max(0.,r.y);
    }
    float haze=1.-exp(-.00051*dist*dist);
    vec3 fog=mix(vec3(.065,.092,.183),vec3(.27,.38,.63),smoothstep(8.,65.,dist));
    frag=vec4(mix(c,fog,haze),1.);
}
