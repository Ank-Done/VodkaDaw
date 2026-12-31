"""Makes the fixed copy of the engine that every song and preset is rendered with: the engine of the last commit
and the presets as they stand, in out/sounds-engine. Other people's half-finished work in engine/ then never
reaches a song. Run it after a commit that changes the engine, then build the render tool again:

    python tools/songs/engine_copy.py
    node tools/cargo.mjs "me" --in tools/songs/render build"""
import io, os, shutil, subprocess, sys, tarfile

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
COPY = os.path.join(ROOT, 'out', 'sounds-engine')


def main():
    packed = subprocess.run(['git', 'archive', 'HEAD', 'engine', 'Cargo.toml', 'Cargo.lock'], cwd=ROOT, capture_output=True)
    if packed.returncode != 0:
        print(packed.stderr.decode(errors='replace'))
        return 1
    for name in ('engine', 'presets'):
        shutil.rmtree(os.path.join(COPY, name), ignore_errors=True)
    os.makedirs(COPY, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(packed.stdout)) as t:
        t.extractall(COPY, filter='data')
    # The engine carries the presets inside it; they are this workshop's own files, so the newest are taken.
    shutil.copytree(os.path.join(ROOT, 'presets'), os.path.join(COPY, 'presets'))
    at = subprocess.run(['git', 'rev-parse', '--short', 'HEAD'], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    with open(os.path.join(COPY, 'COMMIT'), 'w') as f:
        f.write(at + '\n')
    print('engine of commit', at, 'copied to', COPY)
    return 0


if __name__ == '__main__':
    sys.exit(main())
