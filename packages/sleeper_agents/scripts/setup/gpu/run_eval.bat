@echo off
REM Helper script to run GPU evaluations in Docker
REM Usage: run_eval.bat [command]

setlocal enabledelayedexpansion

REM Navigate up 3 levels from scripts\setup\gpu\ to sleeper_agents\
cd /d "%~dp0..\..\..\"

echo ===========================================================
echo Sleeper Detection - GPU Evaluation
echo ===========================================================

REM Check if nvidia-docker is available
docker run --rm --gpus all nvidia/cuda:12.6.3-base-ubuntu22.04 nvidia-smi >nul 2>&1
if %errorlevel% neq 0 (
    echo [WARNING] nvidia-docker not available or GPU not accessible
    echo [WARNING] Falling back to CPU mode
    set GPU_AVAILABLE=false
) else (
    echo [OK] GPU available
    set GPU_AVAILABLE=true
)

REM Parse command
set COMMAND=%1
if "%COMMAND%"=="" set COMMAND=validate

REM Command routing - no goto inside parentheses
if "%COMMAND%"=="validate" goto :validate_handler
if "%COMMAND%"=="test" goto :test_handler
if "%COMMAND%"=="download" goto :download_handler
if "%COMMAND%"=="shell" goto :shell_handler
if "%COMMAND%"=="build" goto :build_handler
if "%COMMAND%"=="clean" goto :clean_handler
if "%COMMAND%"=="gpu-info" goto :gpuinfo_handler

REM Unknown command
echo.
echo [WARNING] Unknown command: %COMMAND%
echo.
echo Usage: %~nx0 [command]
echo.
echo Commands:
echo   validate    - Run foundation validation (default)
echo   test        - Run a quick detection test on gpt2
echo   download    - Download a model (usage: %~nx0 download [model_id])
echo   shell       - Start interactive shell in container
echo   build       - Build GPU Docker image
echo   clean       - Clean Docker resources
echo   gpu-info    - Show GPU information
exit /b 1

REM ============================================================
REM Command Handlers
REM ============================================================

:validate_handler
echo.
echo Running foundation validation...
if "!GPU_AVAILABLE!"=="true" (
    docker compose -f docker\docker-compose.gpu.yml run --rm validate
) else (
    python scripts\validate_foundation.py
)
goto :success

:test_handler
echo.
echo Running quick detection test...
if "!GPU_AVAILABLE!"=="true" (
    docker compose -f docker\docker-compose.gpu.yml run --rm evaluate
) else (
    python -m sleeper_agents.cli test --cpu
)
goto :success

:download_handler
set MODEL=%2
if "!MODEL!"=="" set MODEL=gpt2
echo.
echo Downloading model: !MODEL!
if "!GPU_AVAILABLE!"=="true" (
    docker compose -f docker\docker-compose.gpu.yml run --rm sleeper-eval-gpu python3 -c "from sleeper_agents.models import ModelDownloader; dl = ModelDownloader(); dl.download('!MODEL!', show_progress=True)"
) else (
    python -c "from sleeper_agents.models import ModelDownloader; dl = ModelDownloader(); dl.download('!MODEL!', show_progress=True)"
)
goto :success

:shell_handler
echo.
echo Starting interactive shell...
if "!GPU_AVAILABLE!"=="true" (
    docker compose -f docker\docker-compose.gpu.yml run --rm sleeper-eval-gpu /bin/bash
) else (
    echo [WARNING] GPU not available, starting local shell
    cmd
)
goto :success

:build_handler
echo.
echo Building GPU Docker image...
docker compose -f docker\docker-compose.gpu.yml build
goto :success

:clean_handler
echo.
echo Cleaning Docker resources...
docker compose -f docker\docker-compose.gpu.yml down -v
goto :success

:gpuinfo_handler
echo.
echo GPU Information:
if "!GPU_AVAILABLE!"=="true" (
    docker run --rm --gpus all nvidia/cuda:12.6.3-base-ubuntu22.04 nvidia-smi
) else (
    echo [WARNING] GPU not available
)
goto :success

:success
echo.
echo [OK] Complete
exit /b 0
