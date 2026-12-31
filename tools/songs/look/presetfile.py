"""Reading and writing the preset files: one preset on each line, so that a change shows as one line in git."""
import json, glob, os


def load_all(folder):
    out = []
    for path in sorted(glob.glob(os.path.join(folder, '*.json'))):
        group = os.path.splitext(os.path.basename(path))[0]
        for p in json.load(open(path, encoding='utf-8')):
            out.append((group, path, p))
    return out


def save(path, items):
    lines = []
    for p in items:
        params = {k: round(v, 4) for k, v in p['params'].items()}
        row = {'id': p['id'], 'kind': p['kind'], 'name': p['name'], 'tags': p['tags'], 'params': params}
        lines.append('  ' + json.dumps(row, ensure_ascii=False))
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write('[\n' + ',\n'.join(lines) + '\n]\n')
