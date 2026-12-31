"""Which preset of VodkaDaw stands for which voice of the games. The games' voices are functions with their own
numbers; here each is given the nearest sound that ships with the program, and a few knobs are turned towards the
numbers the song asked for. The colour that is still off afterwards is the equaliser's work (see match.py)."""
import math


def nearest(track):
    """(preset id, knobs to change) for one track of a game song."""
    v, p = track['voice'], track.get('params') or {}
    if v == 'kick':
        tune = {'tune': round(12 * math.log2(p.get('f0', 49) / 49.0), 1)}
        if p.get('drive', 1) >= 2.5:
            return 'kit.techno.kick', tune
        if p.get('click', 0) >= 0.5:
            return 'kit.dnb.kick', tune
        if p.get('decay', 0.2) >= 0.4 or p.get('click', 0.3) <= 0.1:
            return 'kit.lofi.kick', dict(tune, decay=0.62 if p.get('decay', 0.2) >= 0.4 else 0.4)
        return 'kit.house.kick', tune
    if v == 'snare':
        return ('kit.dnb.snare', {}) if p.get('color', 3000) >= 4000 else ('drum.snare', {'decay': 0.6})
    if v == 'clap':
        return 'kit.house.clap', {}
    if v == 'hat':
        d = p.get('decay', 0.03)
        if d >= 1:
            return 'drum.crash', {}
        if d >= 0.4:
            return 'kit.dnb.ride', {}
        if d >= 0.15:
            return 'drum.open-hat', {'decay': 0.4}
        return ('kit.techno.hat', {}) if p.get('metal', 0) > 0.9 else ('drum.closed-hat', {})
    if v == 'shaker':
        return 'kit.house.shaker', {}
    if v == 'swish':
        return 'kit.latin.maraca', {'decay': 0.75, 'tone': 0.35}
    if v == 'membrane':
        if 'bend' in p:
            return 'drum.tom', {'decay': 0.4}
        return ('kit.latin.conga-alta', {'tune': 0}) if p.get('slap', 0) >= 0.4 else ('kit.latin.conga-baja', {'tune': 0})
    if v == 'tick':
        return 'kit.techno.tick', {}
    if v == 'metal':
        kind = p.get('kind', 0)
        if kind == 1:
            return 'bell.glockenspiel', {'decay': 0.9}
        return 'drum.rim', {'model': 14, 'decay': 0.8 if kind == 2 else 0.45, 'tone': p.get('bright', 0.5)}
    if v == 'sweep':
        return 'fx.subida-de-ruido', {}
    if v == 'impact':
        return 'fx.impacto', {}
    if v == 'synth':
        if p.get('uni', 1) >= 3 and 'sub' in p:
            return 'bass.reese', {'cutoff': p.get('cut', 500) * 1.3}
        if 'pulse' in p and 'sub' in p:
            return ('bass.sierra' if p['pulse'] == 0 else 'bass.punteado'), {}
        if 'scoop' in p:
            return 'brass.seccion', {}
        if p.get('att', 0) >= 0.3:
            return 'pad.calido', {'cutoff': min(4000, p.get('cut', 900) * 1.4), 'attack': p['att'], 'release': p.get('rel', 1)}
        if p.get('uni', 1) >= 5 and p.get('att', 0) > 0.05:
            return 'strings.conjunto', {}
        if p.get('uni', 1) >= 5:
            return 'stab.acorde', {}
        return 'pluck.corto', {}
    if v == 'pluck':
        if p.get('pluckHz', 0) >= 9000:
            return 'keys.clavinet', {}
        return ('bass.dedos', {}) if p.get('dark', 0) >= 0.4 else ('pluck.arpa', {'decay': 1.4})
    if v == 'ep':
        return ('keys.digital', {}) if p.get('index', 1) >= 3 else ('keys.piano-electrico', {})
    if v == 'choir':
        return ('choir.ninos', {}) if p.get('vowel') == 0.5 else ('choir.ah', {})
    if v == 'bell':
        return ('bell.campana', {'decay': 3}) if p.get('decay', 1) >= 2 else ('bell.fm', {'decay1': 1.2, 'decay2': 0.6, 'release1': 0.6, 'release2': 0.6})
    return {'glass': ('bell.cristal', {}), 'musicbox': ('bell.caja-de-musica', {}), 'marimba': ('bell.marimba', {}), 'lead': ('lead.sierra', {'mode': 0}),
            'whistle': ('lead.silbido', {'mode': 0}), 'organ': ('organ.jazz', {}), 'sub': ('bass.redondo', {'mode': 2, 'glide': 0.05})}.get(v, ('keys.piano-electrico', {}))
