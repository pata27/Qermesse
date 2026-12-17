"""Rebuild the original Qermesse score. Run with Python 3, NumPy and FFmpeg.
The game only needs the baked stereo PCM files, never Python or FFmpeg.
"""
import subprocess
from pathlib import Path
import numpy as np

OUT = Path(__file__).resolve().parent
SR = 48000
BAR = 2.0  # 120 BPM
PI = np.pi
rng = np.random.default_rng(7451)


def clock(seconds):
    return np.arange(round(seconds * SR)) / SR


def note(key):
    return 440 * 2 ** ((key - 69) / 12)


def sine(hz, t):
    return np.sin(2 * PI * hz * t)


def noise(n, low, high):
    bins = np.fft.rfftfreq(n, 1 / SR)
    mask = np.minimum(1, (bins / low) ** 3) / (1 + (bins / high) ** 6)
    x = np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * mask, n=n)
    return x / np.std(x)


def edge(t, attack=.006, release=.035):
    return np.minimum(1, t / attack) * np.minimum(1, (t[-1] - t) / release)


def pan(x, pos=0):
    return x[:, None] * np.sqrt([1 - pos, 1 + pos])


def send(bus, at, x, pos=0):
    if x.ndim == 1:
        x = pan(x, pos)
    start = round(at * SR) % len(bus)
    n = min(len(x), len(bus) - start)
    bus[start:start + n] += x[:n]
    bus[:len(x) - n] += x[n:]


def space(x, wet=.25, wrap=False):
    # Early reflections followed by alternating, progressively softer taps.
    y = x.copy()
    for j, delay in enumerate([.027, .049, .083, .123, .188, .25, .375, .5, .75]):
        n = int(delay * SR)
        z = np.roll(x[:, ::-1] if j % 2 else x, n, axis=0)
        if not wrap:
            z[:n] = 0
        y += wet * z * [.4, .31, .22, .16, .21, .16, .52, .12, .23][j]
    return y


def save(name, x, peak=.87):
    if x.ndim == 1:
        x = pan(x)
    x = x - x.mean(axis=0)
    x *= peak / np.max(np.abs(x))
    print(name, len(x) / SR, 's, RMS', round(20 * np.log10(np.std(x)), 1), 'dB')
    (OUT / (name + '.pcm')).write_bytes(np.rint(x * 32767).astype('<i2').tobytes())


def keys(key, length, bright=False):
    t = clock(length)
    hz = note(key)
    # Detuned stereo voices, octave shimmer and a closing harmonic envelope.
    voice = np.zeros((len(t), 2))
    for j, detune in enumerate([-.004, .003, 0.]):
        phase = 2 * PI * hz * (1 + detune) * t + .13 * sine(4.3, t)
        tone = np.zeros(len(t))
        for k in range(1, 10 if bright else 6):
            tone += np.sin(phase * k) * np.exp(-t * (k - 1) * (2 if bright else .34)) / k**1.25
        voice += pan(tone, [-.78, .78, 0][j]) / 3
    env = edge(t, .004 if bright else .08, min(.25, length / 2))
    return voice * (env * np.exp(-t * (4.4 if bright else .6)))[:, None]


def drums(bus, bar):
    base = bar * BAR
    for i in range(4):
        t = clock(.47)
        kick = np.sin(2 * PI * (48 * t + 3.6 * (1 - np.exp(-t * 44))))
        kick += .1 * noise(len(t), 1300, 6200) * np.exp(-t * 360)
        send(bus, base + i * .5, .86 * np.tanh(kick * 1.5) * np.exp(-t * 10) * edge(t, .0006))
        if i % 2:
            t = clock(.31)
            sn = noise(len(t), 860, 6700)
            env = sum(np.where(t >= d, np.exp(-(t-d)*k), 0) for d,k in [(0,95),(.011,88),(.022,19)])
            x = sn * env * .13 + .36 * sine(192, t) * np.exp(-t * 26)
            send(bus, base + i * .5, x * edge(t, .0004))
    for j in range(16):
        if j % 4 == 0:
            continue
        t = clock(.18)
        loud = j % 4 == 2
        hat = noise(len(t), 6500, 13000) * np.exp(-t * (24 if loud else 82))
        send(bus, base + j * .125 + (j % 2) * .009,
             hat * (.074 if loud else .033) * edge(t, .001), .34 * (-1)**j)


# D minor, B flat major, F major, C suspended. Second phrase answers an octave up.
chords = [(38,[53,57,60,64]), (34,[53,57,62,65]), (29,[53,57,60,67]), (36,[52,55,62,64])]
patterns = [[69,72,76,74,69,67], [65,69,72,74,72,69], [69,72,79,76,74,72], [67,72,74,76,72,67]]
t = clock(16)
rhythm = np.zeros((len(t),2))
harmony = rhythm.copy()
lead = rhythm.copy()
for bar in range(8):
    root, chord = chords[bar % 4]
    drums(rhythm, bar)
    for k in chord:
        send(harmony, bar*2, keys(k,2.38)*.117)
    for j, off in enumerate([0, .375, .75, 1, 1.375, 1.75]):
        length = [.35,.29,.22,.33,.32,.23][j]
        tm = clock(length)
        hz = note(root + (12 if j in (2,5) else 0))
        ph = 2 * PI * hz * tm
        b = np.tanh(1.3*np.sin(ph) + .36*np.sin(2*ph) + .23*np.sin(3*ph)*np.exp(-tm*8))
        send(harmony, bar*2+off, .44*b*edge(tm,.004,.045)*np.exp(-tm*1.35))
    for j, off in enumerate([0,.375,.625,1,1.375,1.75]):
        key = patterns[bar%4][j] + (12 if bar>=4 and j in [1,4] else 0)
        send(lead, bar*2+off, .44*keys(key,.69,True))
    for j in range(8):
        send(lead, bar*2+j*.25+.125, .105*keys(chord[(j+bar)%4]+12,.27,True))
    if bar in (3,7):
        tm=clock(.94)
        swell=noise(len(tm),800,7200)*np.sin(tm*PI/.94)**2
        send(lead,bar*2+1.06,.062*swell)
duck = (1 - .77 * np.exp(-(t % .5)*13))[:,None]
save('circuit',np.tanh(.92*(rhythm + space(harmony,.15,True)*duck)))
save('pursuit',space(lead,.58,True)*duck,.78)

# The countdown, starting chord and finish all quote the same D–A–C–D motif.
def chime(key, seconds):
    t=clock(seconds)
    body = sum(sine(note(key)*r,t)*g*np.exp(-t*k) for r,g,k in
               [(1,1,4.5),(2,.31,7),(3.01,.14,11),(4.02,.08,16)])
    return body*edge(t,.002,.07)


for name, notes, length in [
    ('tick', [(0,74)], .52), ('start',[(0,74),(.085,81),(.17,86)],1.2),
    ('fault',[(0,65),(.155,61)],.82), ('select',[(0,81)],.15),
    ('victory',[(0,74),(.17,81),(.33,84),(.5,86),(.875,89),(1.25,88),(1.5,86)],4.4)]:
    result=np.zeros((len(clock(length)),2))
    for offset,key in notes:
        send(result,offset,chime(key,min(length-offset,1.5)),.13 if key%2 else -.13)
    if name in ('start','victory'):
        for k in ([38,57,62,65,69] if name=='start' else [38,50,53,57,60,64,69]):
            send(result,0,keys(k,length*.82)*.36)
    save(name,space(result,.52)*edge(clock(length),.001,min(.21,length*.47))[:,None])

t=clock(.6)
save('sweep',pan(noise(len(t),540,6800)*np.sin(PI*t/.6)**3)*np.stack([1-t/.6,t/.6],axis=1))
t=clock(2)
# Integer cycles give the wheel, chain and bearing noise a seamless loop.
tooth=(t*54)%1
chain=noise(len(t),3200,7600)*np.exp(-tooth*6)*.24
wheel=noise(len(t),145,1350)*(.32+.045*sine(6,t))
save('wheel',wheel+chain+.095*sine(108,t)+.046*sine(216,t)+.06*sine(54,t))


def sample(name):
    raw=subprocess.check_output(['ffmpeg','-v','error','-i',str(OUT.parent/'samples'/(name+'.ogg')),
                                 '-ar',str(SR),'-ac','1','-f','f32le','-'])
    return np.frombuffer(raw,'<f4').astype(float)


crowd=sample('clameur')
x=pan(crowd,-.48)+pan(np.roll(crowd[::-1],17011),.48)*.53
save('stands',space(x,.48,True))
save('bell',space(pan(sample('cloche')),.38))
