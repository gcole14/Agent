@echo off
setlocal
cd /d "%~dp0"
echo Agent - Windows x64 GPU setup
echo Keep this folder in its permanent location. First setup downloads several GB.
rem Opening Setup.cmd inside a ZIP copies only this file to a temp folder.
for %%F in (voice\requirements.txt voice\models.lock voice\cuda.lock voice\worker.py) do if not exist "%%F" goto unpacked
where nvidia-smi >nul 2>&1 || goto gpu
nvidia-smi --query-gpu=name --format=csv,noheader || goto gpu
set "UV=uv.exe"
if exist ".\uv.exe" set "UV=.\uv.exe"
if not exist ".\uv.exe" where uv.exe >nul 2>&1 || goto nouv
if not exist target\release\agent.exe goto build
if not exist target\release\studio.exe goto build
:built
if not exist local mkdir local
if not exist local\models\Scripts\python.exe "%UV%" venv --python 3.11 local\models || goto failed
if not exist local\voice-env\Scripts\python.exe "%UV%" venv --python 3.11 local\voice-env || goto failed
"%UV%" pip install --python local\voice-env\Scripts\python.exe -r voice\requirements.txt || goto failed
"%UV%" pip install --python local\models\Scripts\python.exe --no-deps -r voice\models.lock || goto failed
"%UV%" pip install --python local\models\Scripts\python.exe --no-deps -r voice\cuda.lock --index-url https://download.pytorch.org/whl/cu128 || goto failed
echo Loading Chatterbox and Whisper on the GPU...
local\models\Scripts\python.exe -B voice\worker.py --setup || goto failed
target\release\agent.exe --check-session || goto failed
if not exist local\voices\jarvis.mp3 echo Note: local\voices has no voice clips yet. Add jarvis.mp3, ultron.mp3 and cowboy.mp3 there, 6-30 seconds each, to hear spoken replies. See README.
if /i "%~1"=="--test" exit /b 0
rem The installer makes its own shortcuts and offers to launch Agent.
if /i "%~1"=="--installed" exit /b 0
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $d=[Environment]::GetFolderPath('Desktop'); Remove-Item -LiteralPath ([IO.Path]::Combine($d,'Companion.lnk')) -ErrorAction SilentlyContinue; $s=(New-Object -ComObject WScript.Shell).CreateShortcut([IO.Path]::Combine($d,'Agent.lnk')); $s.TargetPath=(Resolve-Path 'target/release/agent.exe').Path; $s.WorkingDirectory=$PWD.Path; $s.IconLocation=$s.TargetPath+',0'; $s.Save()" || goto failed
start "" "target\release\agent.exe"
exit /b 0
:build
where cargo >nul 2>&1 || goto nobuild
echo Building Agent from source. The first build takes several minutes...
cargo build --release -p studio -p agent || goto failed
goto built
:unpacked
echo.
echo Setup can't find the other Agent files next to it in:
echo   %CD%
echo If you opened Setup.cmd from inside the ZIP, close this window, right-click the ZIP,
echo choose Extract All, then run Setup.cmd from the extracted folder.
goto stop
:nobuild
echo.
echo This folder is the Agent source code, so agent.exe and studio.exe still need to be built.
echo Install Rust from https://rustup.rs with the Visual Studio C++ build tools it offers,
echo then open a new window and run Setup again. Or download a ready-built Agent kit instead.
goto stop
:nouv
echo.
echo Setup needs uv to install Python. Install it with:  winget install astral-sh.uv
echo then open a new window and run Setup again.
goto stop
:gpu
echo This build needs an NVIDIA GPU and compatible NVIDIA driver.
:failed
echo Setup failed. Check the messages above and local\session.log if present. Run Setup again to retry.
:stop
if /i not "%~1"=="--test" pause
exit /b 1
