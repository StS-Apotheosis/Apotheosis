import os,sys,traceback
from pathlib import Path
root=Path(sys.argv[2])
mode=sys.argv[1]
sys.stdout=sys.stderr=open(root/'python.log','w',encoding='utf8',buffering=1)
try:
    print('Python',sys.version)
    import importlib
    print('path',sys.path)
    for entry in ['dyn','site']:
        directory=root/entry
        sys.path.insert(0,str(directory))
        print('directory',directory,directory.is_dir(),len(os.listdir(directory)))
    print('numpy file',(root/'site/numpy/__init__.pyc').is_file())
    importlib.invalidate_caches()
    import json, numpy as np
    print('NumPy',np.__version__)
    from sts_env._native import canonical_fields_json
    print('Rust schema',len(canonical_fields_json()[0]))
    from sts_bridge.seeds import get_long
    model=root/'pi3c10'
    if mode in ('biased','net'):
        from sts_bridge.tests.fake_game import _end_to_end
        result=_end_to_end(model,mode,'ironclad',20,get_long('12345'),'none',True,True,600)
        print(result)
        (root/'result.json').write_text(json.dumps(result))
        assert result['ok']
    elif mode=='local':
        import socket,threading,time
        print("Loading bridge")
        from sts_bridge import agent
        import mobile_advisor
        print("Bridge loaded")
        from sts_bridge.seeds import get_string
        port=int((root/'port').read_text())
        print("Connecting")
        with socket.socket(socket.AF_INET,socket.SOCK_STREAM) as client:
            client.settimeout(30)
            client.connect(('127.0.0.1',port))
            print("Connected")
            client.settimeout(None)
            client.setsockopt(socket.IPPROTO_TCP,socket.TCP_NODELAY,1)
            lock=threading.Lock()
            def send(line):
                with lock:
                    client.sendall((line+'\n').encode('utf8'))
            class Overlay:
                def __init__(self,port):
                    self.errors=0
                def send(self,data):
                    try:
                        send('@hud '+json.dumps(data,ensure_ascii=True,separators=(',',':')))
                        return True
                    except OSError:
                        self.errors+=1
                        return False
                def close(self):
                    pass
            mobile_advisor.install(Overlay)
            class LocalLink(agent.Link):
                initial_state = None

                def recv(self):
                    if self.initial_state is not None:
                        state = self.initial_state
                        self.initial_state = None
                        return state
                    return super().recv()

                def log(self, message):
                    super().log(message)
                    print(message)
                def send(self,command):
                    send(command)
            import base64, binascii
            class FrameReader:
                def __init__(self):
                    self.stream=client.makefile('rb')
                def readline(self):
                    for attempt in range(3):
                        data = self.stream.readline()
                        if not data:
                            return ''
                        try:
                            checksum, encoded = data.rstrip(b'\r\n').split(b' ', 1)
                            raw = base64.b64decode(encoded, validate=True)
                            if binascii.crc32(raw) != int(checksum, 16):
                                raise ValueError('frame checksum mismatch')
                            text = raw.decode('ascii')
                            json.loads(text)
                            return text + '\n'
                        except ValueError as exc:
                            print('Invalid game state', attempt + 1, exc)
                            if attempt == 2:
                                raise
                            # Refresh the snapshot without repeating any game action.
                            send('state')
            sys.stdin=FrameReader()
            out=root/'latest'
            out.mkdir(exist_ok=True)
            for name in ['steps.ndjson','messages.ndjson','agent.log','result.json','divergence.json',
                         'w.ndjson','recover.ndjson','advisor.ndjson']:
                (out/name).unlink(missing_ok=True)
            (root/'canonical_fields.json').write_text(canonical_fields_json()[0])
            search_mode=(root/'site/recipe_full.json').is_file()
            seed=get_long('121KNGWWJF38W' if search_mode else '12345')
            job=dict(mode='shadow',seed=get_string(seed),seed_long=seed,ascension=20,policy='net',
                     policy_seed=0,model=str(model),final_act=True,stop='none',search='off',
                     take_free_kills=False,predict=False,fps=15,pause=0.05,delay=0.0,
                     w_model=str(root/'w_p3c10'),v_model=str(root/'v_c10'),w_port=1,
                     actions=[],out=str(out),advisor=True,advisor_port=1,canon_port=1,recover='always')
            if search_mode:
                job.update(search='full', mobile_root=str(root))
            print("Creating link")
            link=LocalLink(out)
            send('ready')
            # A fresh profile can start on the map instead of at Neow. The
            # first live snapshot also contains the actual unlocks and RNG.
            first = agent.start_run(job, link)
            if first is None:
                raise EOFError("Session closed before the first game state")
            current = first['game_state']
            current_seed = int(current['seed'])
            job.update(attach=True, seed=get_string(current_seed), seed_long=current_seed,
                       ascension=int(current['ascension_level']),
                       final_act=bool(current['selfsts']['final_act']))
            link.initial_state = first
            print("Start", job["seed"], job["ascension"], current.get('floor'), current.get('screen_type'))
            result=agent.run_shadow(job,link)
            print('Session result', result.get('ok'), result.get('why'))
            (out/'result.json').write_text(json.dumps(result,indent=2))
            client.shutdown(socket.SHUT_RDWR)
except (BrokenPipeError, ConnectionResetError):
    print('Game closed the local link')
except BaseException:
    traceback.print_exc()
    raise
