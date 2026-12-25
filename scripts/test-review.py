#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Test a fresh session with generated media. No credentials or storage are inherited."""
import argparse
from fractions import Fraction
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

CLI = Path(os.environ.get('TAPEDECK', Path(__file__).resolve().parents[1] / 'target/debug/tapedeck'))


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


def pictures(path):
    # Compare decoded pictures on the container's exact presentation clock.
    # The framehash muxer alone can round timestamps to a coarser frame rate.
    probe = json.loads(run('ffprobe', '-v', 'error', '-show_entries',
                           'stream=codec_name,profile,level,pix_fmt,width,height,avg_frame_rate,time_base:frame=pts',
                           '-of', 'json', path))
    stream, = probe['streams']
    assert (stream['codec_name'], stream['width'], stream['height']) == ('h264', 320, 180), stream
    clock = Fraction(stream.pop('time_base'))
    times = [frame['pts'] * clock for frame in probe['frames']]
    assert times == [Fraction(i, 24) for i in range(24)], times
    report = run('ffmpeg', '-nostdin', '-v', 'error', '-xerror', '-i', path, '-map', '0:v:0',
                 '-fps_mode', 'passthrough', '-f', 'framehash', '-hash', 'sha256', '-')
    hashes = [line.rsplit(',', 1)[-1].strip() for line in report.splitlines() if not line.startswith('#')]
    assert len(hashes) == len(times) and all(len(h) == 64 for h in hashes)
    return stream, list(zip(times, hashes))


def check_replay(name, path, receipt, original):
    expected, original_receipt = original
    assert receipt == original_receipt, f'{name} requested, applied or measured settings differ from VB03'
    assert pictures(path) == expected, f'{name} stream, decoded pictures or presentation times differ from VB03'
    print(f'PASS {name} matched VB03 settings, probes and 24/24 decoded H.264 pictures and timestamps')


def mac_reader(tmp, bench, pair, original):
    code = tmp / 'main.swift'
    code.write_text(r'''import Foundation
let tape = try Tape.reopen(URL(fileURLWithPath: CommandLine.arguments[1]),
                           progress: Progress(totalUnitCount: 0))
let preview = tape.manifest.settings.preview!
let transfer = try JSONSerialization.jsonObject(with: JSONEncoder().encode(tape.transfer)) as! [String: Any]
let settings = transfer["settings"] as! [String:Any]
let offline = settings["vmaf"] as! [String:Any]
precondition(offline["counts"] as? [Int] == [48,24] && offline["scored"] as? Int == 23)
precondition(offline["source_sha256"] as? [String] == tape.manifest.decks.map(\.sha256))
let recipe = transfer["reviewRecipe"] as! [String:Any]
let variants = recipe["variants"] as! [[String:Any]]
precondition(variants.count == 1 && variants[0]["crf"] as? Int == 28)
precondition(recipe["start_seconds"] as? Int == 1 && recipe["seconds"] as? Int == 1)
let selection = transfer["reviewSelection"] as! [String: Int]
precondition(selection == ["number":1, "count":2] && transfer["review_id"] == nil)
precondition(tape.picks.count == 2 && tape.manifest.settings.startMs == [1000, 0])
precondition(tape.manifest.settings.lengthMs == 1000 && preview.pairs == [[0,0],[2,1]])
precondition(preview.timesUs[0].count == 3 && preview.timesUs[1].count == 2)
precondition(settings["selection"] as? [String:Int] == ["gapStep":1])

// Make a separate, explicit request using only the reopened master and
// selected recipe. Keep the response bytes before QuickEncodes cleans up.
func replay() throws {
    let encoder = try QuickEncodes()
    let config = try QuickEncodes.settings(recipe)
    let tools = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
    let response = try encoder.run(master:tape.picks[0], settings:config, directory:tools, task:VMAFJob())
    precondition(response.count == 1 && encoder.files.count == 1 && tape.current)
    let movie = Data(base64Encoded: response[0]["base64"] as! String)!
    let output = try Data(contentsOf: encoder.files[0].url)
    precondition(movie == output && response[0]["mime"] as? String == "video/mp4")
    try movie.write(to: URL(fileURLWithPath: CommandLine.arguments[3]), options:.withoutOverwriting)
    let receipt = try JSONSerialization.data(withJSONObject: response[0]["receipt"] as! [String:Any])
    try receipt.write(to: URL(fileURLWithPath: CommandLine.arguments[4]), options:.withoutOverwriting)
}
try replay()
''')
    mac = bench / 'desktop/macos'
    src = mac / 'Sources'
    tools = tmp / 'Experiment'
    tools.mkdir()
    for script in (mac/'scripts/quick-encode.py', bench/'tools/framealign-lab', bench/'tools/encode-variants.py'):
        shutil.copyfile(script, tools/script.name)
    run('xcrun', 'swiftc', '-target', os.uname().machine + '-apple-macos14.0',
        '-module-cache-path', tmp/'swift-cache', src/'SelectedFile.swift', src/'Tape.swift',
        src/'TapePair.swift', src/'QuickEncodes.swift', src/'VMAFJob.swift', code, '-o', tmp/'reopen')
    movie = tmp/'native-replay.mp4'
    receipt = tmp/'native-receipt.json'
    run(tmp/'reopen', pair, tools, movie, receipt)
    print('PASS VideoBench Mac reopened the earlier review, cues and unpaired sample with position 1 of 2')
    check_replay('Mac QuickEncodes', movie, json.loads(receipt.read_bytes()), original)


def inventory(folder):
    return {file.relative_to(folder): digest(file) for file in folder.rglob('*') if file.is_file()}


def upgrade(tmp, library, revisions, client, previous):
    # A tape includes its reports, but earlier IDs need independent backups.
    old, new = run(previous, '--version'), run(CLI, '--version')
    assert old != new, 'Select two different TapeDeck versions'
    before = inventory(library)
    for item in revisions:
        run(previous, 'save', library, item['id'], 'before', env=client)
    for item in revisions:
        assert json.loads(run(CLI, 'verify', library, item['id'])) == item
    assert inventory(library) == before

    # Record a new rating after upgrading and recover that revision separately.
    latest = revisions[-1]['id']
    pair = tmp / 'changed'
    run(CLI, 'open', library, latest, 'VB03', pair)
    path = pair / 'Tape.json'
    doc = json.loads(path.read_bytes())
    doc['settings']['ratings'].append(dict(type='motion', score=5, pair=1))
    path.write_text(json.dumps(doc))
    updated = json.loads(run(CLI, 'record', library, latest, 'VB03', pair))
    key = updated['id']
    assert key != latest
    assert {path: value for path, value in inventory(library).items() if path.parts[0] != key} == before
    fresh = tmp / 'after'
    result = json.loads(run(CLI, 'backup', library, key, 'after', fresh, env=client))
    assert result['verified'] and result['reviews'] == 3
    assert json.loads(run(CLI, 'verify', fresh, key)) == updated
    assert inventory(fresh / key) == inventory(library / key)
    run(CLI, 'open', fresh, key, 'VB03', tmp / 'new-rating')
    assert json.loads((tmp / 'new-rating' / 'Tape.json').read_bytes())['settings'] == doc['settings']

    # Restore the original IDs twice. Rollback never touches the upgraded library.
    for reader, name in ((CLI, 'clean'), (previous, 'rollback')):
        target = tmp / name
        for item in revisions:
            run(reader, 'restore', target, item['id'], 'before', env=client)
            assert json.loads(run(reader, 'verify', target, item['id'])) == item
        assert inventory(target) == before
        run(reader, 'open', target, latest, 'VB03', tmp / (name + '-pair'))
        run(reader, 'recipe', target, latest, tmp / (name + '-recipe'))
    assert inventory(tmp / 'clean-pair') == inventory(tmp / 'rollback-pair')
    assert inventory(tmp / 'clean-recipe') == inventory(tmp / 'rollback-recipe')
    assert json.loads(run(CLI, 'verify', library, key)) == updated
    print(f'PASS {old} to {new}, original {len(revisions)} revisions and {len(before)} files '
          'restored exactly on both versions, new rating recovered separately')


def isolated_store(tmp, library, revisions, engine, image, previous):
    saved = revisions[-1]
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
        if previous:
            upgrade(tmp, library, revisions, client, previous)
        for _ in range(2):
            assert json.loads(run(CLI, 'check-store', 'lab', env=client))['marker_verified']
        target = tmp / 'restored'
        run(CLI, 'restore', target, tape_id, 'lab', env=client, reject=True)
        assert not (target/tape_id).exists()
        copy = tmp / 'recovery'
        receipt = json.loads(run(CLI, 'backup', library, tape_id, 'lab', copy, env=client))
        assert receipt['verified'] and receipt['id'] == tape_id and receipt['prefix'] == 'lab'
        assert receipt['reviews'] == 2 and receipt['last_variant'] == 'VB03' and receipt['variants'] == 4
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
    initial = json.loads(run('python3', '-IB', q, 'status', queue, '--verify'))
    assert initial['verified'] and initial['recipe'] == recipe
    baseline = initial['jobs'][2]
    assert baseline['id'] == 'VB03' and baseline['state'] == 'done'
    check = baseline['receipt']
    assert check['schema'] == 'videobench.encode-check.v1'
    assert [r['option'] for r in check['rows']] == [
        'Video', 'Rate', 'Preset', 'Pixel format', 'Size', 'Timing', 'GOP', 'Audio']
    assert check['rows'][1]['requested'] == 'CRF 28' and check['rows'][1]['resolved'] == '-crf 28'
    assert all(r['status'] in ('match', 'info') for r in check['rows'])
    run('python3', '-IB', args.bench/'tools/queue-tape.py', 'export', queue, exported)
    pin = digest(exported / 'Queue.json')
    writer = args.previous or CLI
    assert json.loads(run(writer, 'setup', library))['library'] == str(library)
    run(writer, 'setup', library, reject=True)
    first = json.loads(run(writer, 'import-queue', library, 'Generated test', exported, pin))
    assert first['experiment']['recipe'] == recipe
    assert first['experiment']['tracks'] == json.loads((exported/'Queue.json').read_bytes())['variants']
    pair = tmp/'selected'
    run(writer, 'open', library, first['id'], 'VB03', pair)
    # Simulate a measured preview with an unpaired A sample. These observations
    # exercise the interchange format, they do not assess matcher accuracy.
    doc = json.loads((pair/'Tape.json').read_bytes())
    doc['settings']['preview'] = dict(timesUs=[[1000000,1041667,1083333],[0,83333]],
        pairs=[[0,0],[2,1]], skipped=[False,False], partial=[False,False],
        truncated=[False,False], seek=False)
    doc['settings']['selection'] = dict(gapStep=1)
    # A compact schema fixture, deliberately distinct from preview counts.
    # Browser test review-vmaf.cjs covers a real scored file pair.
    offline = dict(schema='videobench.vmaf.v1', scope='full-files', version='3.2.1',
        player='0.5.10', engine='videobench-web-vmaf/2',
        source_sha256=[digest(pair/'A.mp4'),digest(pair/'B.mp4')],
        models=dict(neg='vmaf_v0.6.1neg', v1='vmaf_v1.0.16_3d0h', legacy='vmaf_v0.6.1'),
        mean_milli=dict(neg=91500, v1=93210, legacy=94000), counts=[48,24], scored=23,
        target=[320,180], signal='bt709', assumed709=[True,True], kernel='bicubic', format='yuv420p')
    doc['settings']['vmaf'] = offline
    (pair/'Tape.json').write_text(json.dumps(doc))
    prior = json.loads(run(writer, 'record', library, first['id'], 'VB03', pair))
    prior_rows = json.loads(run(writer, 'reviews', library, prior['id'], 'VB03'))
    earlier = json.loads((pair/'Tape.json').read_bytes())
    del doc['settings']['vmaf']
    del doc['settings']['selection']
    # Synthetic audio summaries exercise portability on the second revision.
    deck = dict(sampleRate=48000, frames=48000, binFrames=48000, channels=[[[-0.5, 0.5, 0.2]]])
    doc['settings']['audio'] = dict(decks=[deck, deck], driftUs=[0, None, -10])
    doc['settings']['readings'] = [[0, 0], [4, 2.5], [2, 1]]
    doc['settings']['ratings'] = [dict(type='overall', score=4, pair=None),
                                  dict(type='detail', score=3, pair=2)]
    doc['settings']['preview']['pairs'].insert(1, [1, 1])
    doc['settings']['preview']['pairs'][2][1] = 2
    doc['settings']['preview']['timesUs'][1].insert(1, 41667)
    (pair/'Tape.json').write_text(json.dumps(doc))
    saved = json.loads(run(writer, 'record', library, prior['id'], 'VB03', pair))
    for folder in (queue, exported, pair):
        shutil.rmtree(folder)
    source.unlink()
    config.unlink()
    if args.minio_image:
        library = isolated_store(tmp, library, [first, prior, saved], args.engine,
                                 args.minio_image, args.previous)
    assert json.loads(run(CLI, 'verify', library, saved['id'])) == saved
    rows = json.loads(run(CLI, 'reviews', library, saved['id'], 'VB03'))
    assert len(rows) == 2 and rows[:1] == prior_rows
    assert [row['summary']['samples'] for row in rows] == [[3, 2], [3, 3]]
    assert rows[0]['summary']['vmaf'] == {k: offline[k] for k in
        ('scope','counts','scored','target','mean_milli','signal','assumed709')}
    assert 'vmaf' not in rows[1]['summary']
    print('PASS the offline fixture stayed bound to the first result only')
    previous = rows[0]['review_id']
    key = rows[1]['review_id']
    assert previous != key
    restored = tmp/'previous'
    chosen = json.loads(run(CLI, 'open', library, saved['id'], 'VB03', restored, '--review', previous))
    assert chosen['selected_review_id'] == previous
    assert json.loads((restored/'Tape.json').read_bytes()) == dict(earlier, review_id=previous)
    assert digest(restored/'B.mp4') == baseline['sha256']
    original = pictures(restored/'B.mp4'), check
    if args.native:
        mac_reader(tmp, args.bench, restored, original)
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
            assert reopened == dict(doc, review_id=key)
        else:
            assert 'preview' not in reopened['settings']
        assert result['history'] == [
            dict(variant='VB03', parent=first['id'], pairs=2, review_id=previous),
            dict(variant='VB03', parent=prior['id'], pairs=3, review_id=key)]
        assert result['selected_review_id'] == (key if i == 2 else None)
    print('PASS four real encodes, worker receipts and two reviews with audio only in the second')

    # A single-track rerun is renumbered VB01. Its receipt must still identify VB03.
    replay = tmp/'replay'
    receipt = json.loads(run(CLI, 'recipe', library, saved['id'], replay, '--variant', 'VB03'))
    assert receipt['sweep_sha256'] == digest(replay/'sweep.json')
    assert receipt['master_sha256'] == digest(replay/'master.mp4') == first['master']['sha256']
    assert receipt['outputs'] == [dict(output='VB01', source_variant='VB03',
                                       source_sha256=first['variants'][2]['sha256'])]
    selected = dict(recipe, variants=[recipe['variants'][2]])
    assert json.loads((replay/'sweep.json').read_bytes()) == selected
    assert json.loads((replay/'Source.json').read_bytes()) == receipt
    run('python3', '-IB', q, 'init', queue, replay/'master.mp4', replay/'sweep.json')
    run('python3', '-IB', q, 'worker', queue, '--name', 'repeat')
    verified = json.loads(run('python3', '-IB', q, 'status', queue, '--verify'))
    assert verified['verified'] and verified['source_sha256'] == first['master']['sha256']
    worker, = verified['jobs']
    assert worker['file'] == 'VB01/VB01.mp4' and worker['state'] == 'done'
    check_replay('Worker', queue/worker['file'], worker['receipt'], original)
    run('python3', '-IB', args.bench/'tools/queue-tape.py', 'export', queue, exported)
    rerun = json.loads(run(CLI, 'import-queue', library, 'Repeat', exported, digest(exported/'Queue.json')))
    assert rerun['experiment']['recipe'] == selected
    assert rerun['experiment']['history'] == []
    assert rerun['master'] == first['master']
    assert json.loads(run(CLI, 'verify', library, saved['id'])) == saved
    print('PASS selected recipe reran on the worker and reimported without inheriting old measurements')
    if args.lab:
        with tempfile.TemporaryDirectory(dir=args.lab_root or tmp) as scratch:
            lab = Path(scratch).resolve()/'standalone'
            run('python3', '-IB', args.bench/'tools/framealign-lab', '--config', replay/'sweep.json',
                '--out', lab, replay/'master.mp4')
            results = json.loads((lab/'results.json').read_bytes())
            assert results['settings'] == selected and len(results['results']) == 1
            row = results['results'][0]
            assert row['source_sha256'] == first['master']['sha256'] and row['crf'] == 28
            assert row['start_seconds'] == 1 and row['seconds'] == 1
            check_replay('FrameAlign CLI', lab/row['movie'], row['receipt'], original)
            print('PASS standalone FrameAlign rerun used the saved master, excerpt and selected CRF')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('bench', type=Path, help='Trusted VideoBench source checkout')
    parser.add_argument('--lab', action='store_true', help='Run the selected recipe locally with FrameAlign')
    parser.add_argument('--lab-root', type=Path, help='Temporary output volume for the standalone lab and its free space reserve')
    parser.add_argument('--native', action='store_true', help='Reopen and replay the recipe with the macOS reader and encoder')
    parser.add_argument('--minio-image', help='Local test image including MinIO, Python 3 and boto3')
    parser.add_argument('--previous', type=Path, help='Earlier TapeDeck CLI for an upgrade and rollback test')
    parser.add_argument('--engine', choices=['podman','docker'], default='podman')
    args = parser.parse_args()
    if args.previous and not args.minio_image:
        parser.error('--previous requires --minio-image')
    with tempfile.TemporaryDirectory() as folder:
        test(Path(folder).resolve(), args)
