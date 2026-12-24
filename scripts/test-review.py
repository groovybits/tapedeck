#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Test a fresh session with generated media. No credentials or storage are inherited."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import time
from urllib.request import urlopen

CLI = Path(__file__).resolve().parents[1] / 'target/debug/tapedeck'


def run(*cmd, env=None, reject=False):
    p = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=120)
    if reject:
        assert p.returncode != 0
    elif p.returncode:
        raise RuntimeError(f'{Path(cmd[0]).name} exited with {p.returncode}' +
                           ('' if env else ' ' + p.stderr[-500:]))
    return p.stdout.strip()


def digest(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def mac_reader(tmp, bench, pair):
    code = tmp / 'main.swift'
    code.write_text('''import Foundation
let tape = try Tape.reopen(URL(fileURLWithPath: CommandLine.arguments[1]),
                           progress: Progress(totalUnitCount: 0))
let preview = tape.manifest.settings.preview!
precondition(tape.picks.count == 2 && tape.manifest.settings.startMs == [1000, 0])
precondition(tape.manifest.settings.lengthMs == 1000 && preview.pairs == [[0,0],[2,1]])
precondition(preview.timesUs[0].count == 3 && preview.timesUs[1].count == 2)
''')
    src = bench / 'desktop/macos/Sources'
    run('xcrun', 'swiftc', '-target', os.uname().machine + '-apple-macos14.0',
        '-module-cache-path', tmp/'swift-cache', src/'SelectedFile.swift', src/'Tape.swift',
        src/'TapePair.swift', code, '-o', tmp/'reopen')
    run(tmp/'reopen', pair)
    print('PASS VideoBench Mac reopened the saved pair, cues and unpaired sample')


def isolated_store(tmp, library, saved, engine, image):
    # Run only an operator-selected local test image. No mounts or existing buckets.
    env = dict(PATH=os.environ['PATH'], HOME=os.environ['HOME'],
               MINIO_ROOT_USER=secrets.token_hex(12), MINIO_ROOT_PASSWORD=secrets.token_hex(24),
               MINIO_BROWSER='off', MINIO_UPDATE='off')
    cid = run(engine, 'run', '--rm', '--pull=never', '--detach',
              '--tmpfs', '/data:rw,size=64m,mode=1777', '--publish', '127.0.0.1::9000',
              '--user', '65532:65532', '--cap-drop=all', '--env', 'MINIO_ROOT_USER',
              '--env', 'MINIO_ROOT_PASSWORD', '--env', 'MINIO_BROWSER', '--env', 'MINIO_UPDATE',
              '--entrypoint', '/usr/local/bin/minio', image, 'server', '--address', ':9000', '/data', env=env)
    try:
        host = run(engine, 'port', cid, '9000/tcp', env=env)
        assert host.startswith('127.0.0.1:') and host[10:].isdigit()
        for _ in range(60):
            try:
                with urlopen('http://' + host + '/minio/health/ready', timeout=1) as response:
                    if response.status == 200:
                        break
            except OSError:
                pass
            time.sleep(.2)
        else:
            raise RuntimeError('Isolated MinIO did not start')
        client = dict(PATH=env['PATH'], TAPEDECK_S3_ENDPOINT='http://' + host,
                      TAPEDECK_S3_BUCKET='studio-test', AWS_ACCESS_KEY_ID=env['MINIO_ROOT_USER'],
                      AWS_SECRET_ACCESS_KEY=env['MINIO_ROOT_PASSWORD'])
        # Use the internal admin client for setup only. Precreate the first
        # part exactly as it would exist just before an interrupted upload.
        tape_id = saved['id']
        master = saved['master']
        key = 'lab/v1/' + tape_id + '/media/' + master['sha256'] + '/0'
        setup = '''import os, boto3, sys
s=boto3.client("s3",endpoint_url="http://127.0.0.1:9000",aws_access_key_id=os.environ["MINIO_ROOT_USER"],aws_secret_access_key=os.environ["MINIO_ROOT_PASSWORD"])
bucket="studio-test"
'''
        first = (library/tape_id/'master.mp4').read_bytes()
        assert len(first) < 8 * 1024 * 1024
        subprocess.run([engine, 'exec', '-i', cid, '/usr/bin/python3', '-c', setup+'''
s.create_bucket(Bucket=bucket)
s.put_object(Bucket=bucket,Key=sys.argv[1],Body=sys.stdin.buffer.read(),Metadata={"seed":"first"})
''', key], input=first, env=env, check=True, timeout=30)
        for _ in range(2):
            assert json.loads(run(CLI, 'check-store', 'lab', env=client))['marker_verified']
        target = tmp / 'restored'
        run(CLI, 'restore', target, tape_id, 'lab', env=client, reject=True)
        assert not (target/tape_id).exists()
        copy = tmp / 'recovery'
        receipt = json.loads(run(CLI, 'backup', library, tape_id, 'lab', copy, env=client))
        assert receipt['verified'] and receipt['id'] == tape_id and receipt['prefix'] == 'lab'
        assert receipt['reviews'] == 1 and receipt['last_variant'] == 'VB03' and receipt['variants'] == 4
        assert receipt['restored'] == str(copy)
        run(CLI, 'backup', library, tape_id, 'lab', copy, env=client, reject=True)
        assert json.loads(run(CLI, 'verify', copy, tape_id)) == saved
        print('PASS fixed marker, verified four tracks and measured VB03 review in a new library, refused reuse')
        run(CLI, 'save', library, tape_id, 'lab', env=client)
        run(engine, 'exec', cid, '/usr/bin/python3', '-c', setup+'''
assert s.head_object(Bucket=bucket,Key=sys.argv[1])["Metadata"]["seed"]=="first"
''', key, env=env)
        run(CLI, 'restore', target, tape_id, 'lab', env=client)
        assert json.loads(run(CLI, 'verify', target, tape_id)) == saved
        print('PASS isolated MinIO refused incomplete restore, reused first part, verified retry and restore')
        return copy
    finally:
        run(engine, 'stop', '--time', '4', cid, env=env)


def test(tmp, args):
    source, config = tmp/'original.mp4', tmp/'settings.json'
    queue, exported, library = tmp/'queue', tmp/'export', tmp/'library'
    q = args.bench/'tools/variant-queue.py'
    run('ffmpeg', '-nostdin', '-v', 'error', '-f', 'lavfi', '-i', 'testsrc2=s=320x180:r=24:d=2',
        '-an', '-c:v', 'libx264', '-threads', '1', '-n', source)
    recipe = dict(schema='videobench.sweep.v1', start_seconds=1, seconds=1,
                  variants=[dict(preset='ultrafast', crf=rate) for rate in (18, 24, 28, 35)])
    config.write_text(json.dumps(recipe))
    run('python3', '-IB', q, 'init', queue, source, config)
    run('python3', '-IB', q, 'worker', queue, '--name', 'fixture-example')
    run('python3', '-IB', args.bench/'tools/queue-tape.py', 'export', queue, exported)
    pin = digest(exported / 'Queue.json')
    assert json.loads(run(CLI, 'setup', library))['library'] == str(library)
    run(CLI, 'setup', library, reject=True)
    first = json.loads(run(CLI, 'import-queue', library, 'Generated test', exported, pin))
    assert first['experiment']['recipe'] == recipe
    assert first['experiment']['tracks'] == json.loads((exported/'Queue.json').read_bytes())['variants']
    pair = tmp/'selected'
    run(CLI, 'open', library, first['id'], 'VB03', pair)
    # Simulate a measured preview with an unpaired A sample. These observations
    # exercise the interchange format, they do not assess matcher accuracy.
    doc = json.loads((pair/'Tape.json').read_bytes())
    doc['settings']['preview'] = dict(timesUs=[[1000000,1041667,1083333],[0,83333]],
        pairs=[[0,0],[2,1]], skipped=[False,False], partial=[False,False],
        truncated=[False,False], seek=False)
    (pair/'Tape.json').write_text(json.dumps(doc))
    saved = json.loads(run(CLI, 'record', library, first['id'], 'VB03', pair))
    for folder in (queue, exported, pair):
        shutil.rmtree(folder)
    source.unlink()
    config.unlink()
    if args.minio_image:
        library = isolated_store(tmp, library, saved, args.engine, args.minio_image)
    assert json.loads(run(CLI, 'verify', library, saved['id'])) == saved
    for i in range(4):
        chosen = tmp/f'pair-{i}'
        variant = f'VB{i+1:02}'
        result = json.loads(run(CLI, 'open', library, saved['id'], variant, chosen))
        assert result['recipe'] == recipe and result['variant'] == variant
        assert result['tracks'] == first['experiment']['tracks']
        assert result['tape_sha256'] == digest(chosen/'Tape.json')
        assert digest(chosen/'A.mp4') == first['master']['sha256']
        assert digest(chosen/'B.mp4') == first['variants'][i]['sha256']
        reopened = json.loads((chosen/'Tape.json').read_bytes())
        if i == 2:
            assert reopened == doc
            if args.native:
                mac_reader(tmp, args.bench, chosen)
        else:
            assert 'preview' not in reopened['settings']
        assert result['history'] == [dict(variant='VB03', parent=first['id'], pairs=2)]
    print('PASS four real encodes, worker receipts, selected review and history across separate processes')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('bench', type=Path, help='Trusted VideoBench source checkout')
    parser.add_argument('--native', action='store_true', help='Compile and run the macOS tape reader')
    parser.add_argument('--minio-image', help='Local test image including MinIO, Python 3 and boto3')
    parser.add_argument('--engine', choices=['podman','docker'], default='podman')
    with tempfile.TemporaryDirectory() as folder:
        test(Path(folder).resolve(),parser.parse_args())
