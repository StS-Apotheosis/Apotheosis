@echo off
rem play [options]: the network plays a whole Ascension 20 run in the real game on a random seed (README.md "Playing";
rem play --help lists the options). Needs "uv run python setup_game.py" first.
rem (-X utf8: the run's table and logs are UTF-8; one Python process, so Ctrl+C closes the game cleanly.)
uv run --project "%~dp0." python -X utf8 -m sts_bridge.play %*
