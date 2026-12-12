@echo off
setlocal
cd /d "%~dp0"
echo Agent - Windows x64 GPU setup
echo Keep this folder in its permanent location. First setup downloads several GB.
where nvidia-smi >nul 2>&1 || goto gpu
nvidia-smi --query-gpu=name --format=csv,noheader || goto gpu
set "UV=uv.exe"
if exist ".\uv.exe" set "UV=.\uv.exe"
if not exist local mkdir local
if not exist local\models\Scripts\python.exe "%UV%" venv --python 3.11 local\models || goto failed
if not exist local\voice-env\Scripts\python.exe "%UV%" venv --python 3.11 local\voice-env || goto failed
"%UV%" pip install --python local\voice-env\Scripts\python.exe -r voice\requirements.txt || goto failed
"%UV%" pip install --python local\models\Scripts\python.exe --no-deps -r voice\models.lock || goto failed
"%UV%" pip install --python local\models\Scripts\python.exe --no-deps -r voice\cuda.lock --index-url https://download.pytorch.org/whl/cu128 || goto failed
echo Loading Chatterbox and Whisper on the GPU...
local\models\Scripts\python.exe -B voice\worker.py --setup || goto failed
target\release\agent.exe --check-session || goto failed
if /i "%~1"=="--test" exit /b 0
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $d=[Environment]::GetFolderPath('Desktop'); Remove-Item -LiteralPath ([IO.Path]::Combine($d,'Companion.lnk')) -ErrorAction SilentlyContinue; $s=(New-Object -ComObject WScript.Shell).CreateShortcut([IO.Path]::Combine($d,'Agent.lnk')); $s.TargetPath=(Resolve-Path 'target/release/agent.exe').Path; $s.WorkingDirectory=$PWD.Path; $s.IconLocation=$s.TargetPath+',0'; $s.Save()" || goto failed
start "" "target\release\agent.exe"
exit /b 0
:gpu
echo This build needs an NVIDIA GPU and compatible NVIDIA driver.
:failed
echo Setup failed. Check the messages above and local\session.log if present. Run Setup again to retry.
if /i not "%~1"=="--test" pause
exit /b 1
