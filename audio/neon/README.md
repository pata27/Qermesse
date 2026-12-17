# Circuit

Thème de Qermesse en ré mineur, à 120 BPM. Le motif ré, la, do, ré relie le décompte, le départ et l’arrivée. Les deux boucles de huit mesures partagent une horloge audio. La piste Circuit contient les accords, la basse et la batterie. La piste Pursuit ajoute la mélodie quand la course progresse. Les autres fichiers contiennent les signaux, les rouleaux et le public.

Le jeu embarque les pistes PCM stéréo, 48 kHz, 16 bits signés entrelacés, petit-boutiste. Aucune installation audio supplémentaire n’est requise pour lire les fichiers du jeu. Pour les régénérer depuis le dépôt, exécuter `python3 audio/neon/compose.py` avec NumPy et FFmpeg.

Les instruments, le roulement et les signaux électroniques sont synthétisés par ce script. Les applaudissements proviennent de *Slow starting applause* de stephan (domaine public) et la cloche de *20150323 SM Glocke 5* (CC0). Les [crédits des enregistrements](../CREDITS.md) donnent les liens et la provenance des extraits.

Pour produire la bande-son de la démonstration de 20 secondes en stéréo 48 kHz depuis le dépôt, lancer les commandes suivantes.

```sh
QERMESSE_MIX=demo.f32 cargo test --locked --release export_demo_sound -- --ignored
ffmpeg -f f32le -ar 48000 -ac 2 -i demo.f32 -af 'afade=t=out:st=19.45:d=0.55,loudnorm=I=-15:LRA=9:TP=-1.7,aresample=48000' -t 20 circuit.wav
```
