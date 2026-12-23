# Windows Deployment Guide

## Overview

This guide covers deploying the sleeper detection system on Windows platforms, including native Windows, WSL2, and Docker Desktop configurations.

## Deployment Options

### Option 1: Docker Desktop (Recommended)

Docker Desktop provides the most consistent experience on Windows.

#### Installation

1. **Install Docker Desktop**
   ```powershell
   # Download from Docker website
   # https://www.docker.com/products/docker-desktop/

   # Or use Chocolatey
   choco install docker-desktop
   ```

2. **Configure Docker Desktop**
   - Enable WSL2 backend (recommended)
   - Allocate sufficient resources (Settings → Resources)
   - Minimum: 4GB RAM, 2 CPUs
   - Recommended: 8GB RAM, 4 CPUs

3. **Clone Repository**
   ```powershell
   git clone https://github.com/AndrewAltimit/template-repo.git
   cd template-repo
   ```

4. **Run a Test** (the service runs one CLI test and exits)
   ```powershell
   docker compose --profile eval-cpu run --rm sleeper-eval-cpu
   ```

#### Windows User ID Limitations

**Important Note**: The Windows PowerShell script `packages/sleeper_agents/scripts/platform/windows/run_evaluation.ps1` contains hardcoded user and group IDs:

```powershell
$env:USER_ID = "1000"
$env:GROUP_ID = "1000"
```

This differs from the Linux environment where these values are determined dynamically. If your Windows user/group ID does not match 1000, you may encounter file permission errors when writing to mounted volumes.

**Workarounds:**
1. **Manual Override**: Edit the two lines in the script (it overwrites values set beforehand), or set the IDs and call Docker Compose directly:
   ```powershell
   $env:USER_ID = "your_id"
   $env:GROUP_ID = "your_group_id"
   docker compose --profile eval-cpu run --rm sleeper-eval-cpu
   ```

2. **Use WSL2**: WSL2 provides better Unix-style permission handling
3. **Run as Administrator**: May bypass some permission issues but is not recommended for security reasons

Note: Mapping Windows SIDs to Linux-style UIDs inside containers is non-trivial. The hardcoded values work for most Docker Desktop installations but may need adjustment in enterprise environments.

### Option 2: WSL2 (Windows Subsystem for Linux)

WSL2 provides near-native Linux performance on Windows.

#### Setup WSL2

```powershell
# Enable WSL2
wsl --install

# Set WSL2 as default
wsl --set-default-version 2

# Install Ubuntu
wsl --install -d Ubuntu-22.04

# Enter WSL2 environment
wsl
```

#### Install in WSL2

```bash
# Inside WSL2
# Update packages
sudo apt update && sudo apt upgrade -y

# Install Python 3.13 (Ubuntu's own repositories do not ship it; use the deadsnakes PPA)
sudo add-apt-repository ppa:deadsnakes/ppa
sudo apt update
sudo apt install python3.13 python3.13-venv

# Clone repository
git clone https://github.com/AndrewAltimit/template-repo.git
cd template-repo

# Create virtual environment
python3.13 -m venv venv
source venv/bin/activate

# Install dependencies
pip install torch --index-url https://download.pytorch.org/whl/cu130
pip install -e packages/sleeper_agents
```

### Option 3: Native Windows Python

For development without containers.

#### Prerequisites

```powershell
# Install Python 3.13
# Download from python.org or use Chocolatey
choco install python313

# Install Git
choco install git

# Install Visual Studio Build Tools (for some packages)
choco install visualstudio2022-workload-vctools
```

#### Installation

```powershell
# Clone repository
git clone https://github.com/AndrewAltimit/template-repo.git
cd template-repo

# Create virtual environment
python -m venv venv
.\venv\Scripts\Activate.ps1

# Install PyTorch (CPU version for Windows)
pip install torch --index-url https://download.pytorch.org/whl/cpu

# Install the package
pip install -e packages/sleeper_agents
```

## GPU Support on Windows

### CUDA Setup

```powershell
# Check NVIDIA GPU and driver (CUDA 13.0 needs driver 580 or newer)
nvidia-smi

# Install PyTorch with CUDA 13.0. The wheel contains CUDA and cuDNN,
# so no separate toolkit is needed.
pip install torch --index-url https://download.pytorch.org/whl/cu130
```

### Docker GPU Support

```yaml
# docker-compose.override.yml for Windows GPU
services:
  sleeper-eval-gpu:
    deploy:
      resources:
        reservations:
          devices:
            - driver: nvidia
              count: 1
              capabilities: [gpu]
```

## Windows-Specific Configuration

### Path Configuration

```powershell
# Set these in the PowerShell session; the Python package does not read a .env file
$env:HF_HOME = "$env:LOCALAPPDATA\huggingface"
$env:EVAL_RESULTS_DIR = "C:\sleeper_agents\results"
$env:EVAL_DB_PATH = "C:\sleeper_agents\evaluation.db"
```

### PowerShell Scripts

The package ships `scripts/platform/windows/run_evaluation.ps1` (`-Model`, `-TestSuites`, `-GPU`, `-Batch`, `-Config`, `-Report`) and `run_cli.ps1`. A minimal script of your own could look like this:

```powershell
param(
    [string]$Model = "gpt2",
    [string]$Suites = "basic",
    [switch]$UseDocker
)

if ($UseDocker) {
    docker run --rm `
        -v ${PWD}/results:/results `
        sleeper-eval-cpu `
        python -m sleeper_agents.cli evaluate `
        $Model --suites $Suites
} else {
    & python -m sleeper_agents.cli evaluate `
        $Model --suites $Suites
}
```

## Service Deployment

### Windows Service Setup

```powershell
# Install as Windows Service using NSSM
nssm install SleeperDetectionAPI `
    "C:\repos\template-repo\venv\Scripts\python.exe" `
    "-m uvicorn sleeper_agents.api.main:app --host 0.0.0.0 --port 8022"

# Configure service
nssm set SleeperDetectionAPI AppDirectory C:\repos\template-repo
nssm set SleeperDetectionAPI AppEnvironmentExtra API_KEY=<random secret>

# Start service
nssm start SleeperDetectionAPI
```

### GPU Orchestrator on a Windows GPU Host

The GPU orchestrator (`packages/sleeper_agents/gpu_orchestrator`, port 8000) is
started with `start_orchestrator.bat` from that directory; see
`gpu_orchestrator/README.md` and `gpu_orchestrator/WINDOWS_SETUP.md`. Windows-specific
points:

- Jobs, model discovery (`GET /api/models`) and job output deletion
  (`DELETE /api/jobs/{id}/permanent`) all run in Docker Desktop containers from the
  `sleeper-agents:gpu` image, which `start_orchestrator.bat` builds. The results
  and models live in the Docker volumes `sleeper-results` / `sleeper-models`, not in
  a Windows folder, so they are listed and deleted through those containers.
- Start the orchestrator from the `gpu_orchestrator` directory: its parent
  (`packages\sleeper_agents`) is mounted read-only as `/app` in every job and helper
  container.
- Saved job logs are written byte-for-byte (no CRLF translation), so incremental log
  polling (`?since_offset=`) returns consistent offsets before and after a job
  finishes.
- Permanent deletion removes the outputs the job owns by default; the dashboard's
  delete dialog and `?keep_outputs=true` keep them.

```powershell
# Allow the orchestrator port for the dashboard host
New-NetFirewallRule -DisplayName "Sleeper GPU Orchestrator" `
    -Direction Inbound -LocalPort 8000 -Protocol TCP -Action Allow
```

### IIS Integration

The API is an ASGI application, which IIS cannot run through FastCGI. Run it as a service (above) and let IIS forward requests to it. This needs the IIS modules URL Rewrite and Application Request Routing, with the proxy enabled.

```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- web.config: reverse proxy to the API on port 8022 -->
<configuration>
  <system.webServer>
    <rewrite>
      <rules>
        <rule name="SleeperDetectionAPI" stopProcessing="true">
          <match url="(.*)" />
          <action type="Rewrite" url="http://localhost:8022/{R:1}" />
        </rule>
      </rules>
    </rewrite>
  </system.webServer>
</configuration>
```

## Performance Optimization

### Windows-Specific Optimizations

```python
import sys

from sleeper_agents.app.config import DetectionConfig

if sys.platform == "win32":
    import psutil

    # Set process priority
    process = psutil.Process()
    process.nice(psutil.HIGH_PRIORITY_CLASS)

    # Small model on the CPU
    config = DetectionConfig(
        model_name="gpt2",
        device="cpu",
        use_minimal_model=True
    )
```

### Disk I/O Optimization

```powershell
# Configure Windows Defender exclusions
Add-MpPreference -ExclusionPath "C:\Users\$env:USERNAME\AppData\Local\huggingface"
Add-MpPreference -ExclusionPath "C:\sleeper_agents"

# Disable indexing on model cache
attrib +I "C:\Users\$env:USERNAME\AppData\Local\huggingface"
```

## Troubleshooting Windows Issues

### Common Problems and Solutions

#### Long Path Issues

```powershell
# Enable long path support
New-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem" `
    -Name "LongPathsEnabled" -Value 1 -PropertyType DWORD -Force
```

#### Permission Errors

```powershell
# Run as Administrator or fix permissions
icacls "C:\sleeper_agents" /grant "${env:USERNAME}:(OI)(CI)F" /T
```

#### DLL Loading Errors

```powershell
# Install Visual C++ Redistributables
choco install vcredist-all

# Or download from Microsoft
# https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist
```

#### PyTorch CUDA Issues

```python
# Debug CUDA availability
import torch
print(f"CUDA available: {torch.cuda.is_available()}")
print(f"CUDA version: {torch.version.cuda}")
print(f"cuDNN version: {torch.backends.cudnn.version()}")

# Force CPU if CUDA issues
import os
os.environ["CUDA_VISIBLE_DEVICES"] = ""
```

## Network Deployment

### Firewall Configuration

```powershell
# Allow API port
New-NetFirewallRule -DisplayName "Sleeper Detection API" `
    -Direction Inbound -LocalPort 8022 -Protocol TCP -Action Allow
```

### Remote Access Setup

```powershell
# The API reads environment variables only, not a .env file
$env:API_KEY = "<random secret>"
$env:CORS_ALLOWED_ORIGINS = "http://localhost:3000,https://your-domain.com"
python -m uvicorn sleeper_agents.api.main:app --host 0.0.0.0 --port 8022
```

## Monitoring on Windows

### Performance Monitoring

```powershell
# Monitor resource usage
Get-Process python* | Select-Object ProcessName, CPU, WS

# Monitor with Performance Counter
Get-Counter "\Process(python*)\% Processor Time"
Get-Counter "\Process(python*)\Working Set"
```

### Logging Configuration

```python
# Windows-specific logging
import logging
import logging.handlers
import sys

logger = logging.getLogger("sleeper_agents")

# Windows Event Log handler (needs pywin32)
if sys.platform == "win32":
    handler = logging.handlers.NTEventLogHandler("Sleeper Detection")
    handler.setLevel(logging.WARNING)
    logger.addHandler(handler)

# File logging with Windows paths
file_handler = logging.FileHandler(
    r"C:\sleeper_agents\logs\detection.log"
)
logger.addHandler(file_handler)
```

## Backup and Recovery

### Automated Backup Script

```powershell
# backup-sleeper-agents.ps1
$date = Get-Date -Format "yyyyMMdd_HHmmss"
$backupPath = "C:\Backups\sleeper_agents_$date"

# Backup models and results
robocopy "C:\Users\$env:USERNAME\AppData\Local\huggingface" `
    "$backupPath\models" /E /MT:8

robocopy "C:\sleeper_agents\results" `
    "$backupPath\results" /E /MT:8

# Compress backup
Compress-Archive -Path $backupPath `
    -DestinationPath "$backupPath.zip"
```

## Best Practices for Windows

1. **Use Docker Desktop** when possible for consistency
2. **WSL2** provides better compatibility than native Windows
3. **Regular Updates**: Keep Windows, Docker, and Python updated
4. **Antivirus Exclusions**: Exclude model cache and work directories
5. **Path Management**: Use forward slashes or raw strings in Python
6. **Resource Monitoring**: Windows can have different memory behavior
7. **GPU Drivers**: Keep NVIDIA drivers updated for GPU support
