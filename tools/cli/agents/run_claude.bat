@echo off
REM run_claude.bat - Start Claude Code, loading Node.js through nvm-windows if needed
REM
REM Usage: run_claude.bat [--unattended] [claude arguments...]

setlocal

REM Keep in step with docs/agents/claude-code-setup.md and the workflows.
set "NODE_VERSION=26.13.0"

REM An npm install of claude belongs to one nvm Node version. A native install
REM needs neither nvm nor Node.
where claude >nul 2>&1
if not errorlevel 1 goto start

where nvm >nul 2>&1
if errorlevel 1 goto missing
call nvm use %NODE_VERSION%
where claude >nul 2>&1
if errorlevel 1 goto missing

:start
if "%~1"=="--unattended" goto unattended
if not "%~1"=="" goto passthrough

choice /c YN /n /m "Skip permission prompts? Claude will run commands without asking. (Y/N): "
if errorlevel 2 goto passthrough

:unattended
REM Forward up to 8 further arguments (%* would still include --unattended)
if "%~1"=="--unattended" shift
call claude --dangerously-skip-permissions %1 %2 %3 %4 %5 %6 %7 %8
exit /b %ERRORLEVEL%

:passthrough
call claude %*
exit /b %ERRORLEVEL%

:missing
echo claude not found. See docs/agents/claude-code-setup.md 1>&2
exit /b 1
