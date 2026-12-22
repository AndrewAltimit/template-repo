# Self-Hosted Runner Setup Guide

This guide documents the setup process for self-hosted GitHub Actions runners used in this container-first project.

## Philosophy

This project uses **self-hosted runners exclusively** to:

- Maintain zero infrastructure costs
- Have full control over the build environment
- Enable caching of Docker images for faster builds
- Support the container-first approach without cloud limitations

## System Requirements

### Operating System

- **Tested on**: Zorin OS 17 (Ubuntu-based)
- **Supported**: Ubuntu 20.04+, Debian 11+, or compatible Linux distributions

### Required Software

1. **Docker** (v20.10+)

   ```bash
   # Install Docker
   curl -fsSL https://get.docker.com -o get-docker.sh
   sudo sh get-docker.sh

   # Add user to docker group
   sudo usermod -aG docker $USER
   # Log out and back in for group changes to take effect
   ```

2. **Docker Compose** (v2.0+)

   ```bash
   # Docker Compose v2 is included with Docker Desktop
   # For standalone installation:
   sudo apt-get update
   sudo apt-get install docker-compose-plugin
   ```

3. **Git** (v2.25+)

   ```bash
   sudo apt-get update
   sudo apt-get install git
   ```

4. **Node.js** (v26.13.0, the current LTS) via nvm

   ```bash
   # Install nvm
   curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.39.0/install.sh | bash
   source ~/.bashrc

   # Install Node.js
   nvm install 26.13.0
   nvm use 26.13.0
   ```

5. **Python** (v3.11+)

   ```bash
   # Only needed for running helper scripts
   # All Python CI/CD operations run in containers with Python 3.13
   python3 --version
   ```

6. **NVIDIA driver** (v580+, GPU hosts only)

   The GPU images (sleeper-agents evaluation, ComfyUI, AI Toolkit) are built on
   CUDA 13.0, which needs driver 580 or newer plus the NVIDIA Container Toolkit.

   ```bash
   nvidia-smi --query-gpu=driver_version --format=csv,noheader
   ```

## GitHub Actions Runner Installation

1. **Download and Configure Runner**

   ```bash
   # Create a directory for the runner
   mkdir ~/actions-runner && cd ~/actions-runner

   # Download the latest runner package (v2.329.0+ required for actions/checkout@v6)
   # Check https://github.com/actions/runner/releases for the latest version
   curl -o actions-runner-linux-x64-2.329.0.tar.gz -L https://github.com/actions/runner/releases/download/v2.329.0/actions-runner-linux-x64-2.329.0.tar.gz

   # Extract the installer
   tar xzf ./actions-runner-linux-x64-2.329.0.tar.gz
   ```

2. **Configure the Runner**

   ```bash
   # Run the configuration script
   # Note: Get your token from GitHub: Settings > Actions > Runners > New self-hosted runner
   ./config.sh --url https://github.com/YOUR_ORG/YOUR_REPO --token YOUR_TOKEN
   ```

3. **Install as a Service**

   ```bash
   # Install the runner as a service
   sudo ./svc.sh install
   sudo ./svc.sh start

   # Check service status
   sudo ./svc.sh status
   ```

## Environment Configuration

### User Permissions

The CI/CD pipeline runs Docker containers with the current user's UID/GID to avoid permission issues:

```bash
# These are automatically set by the scripts
export USER_ID=$(id -u)
export GROUP_ID=$(id -g)
```

Note: We use `USER_ID` and `GROUP_ID` instead of `UID` and `GID` because `UID` is a readonly variable in some shells.

### Docker Configuration

Ensure Docker can be run without sudo:

```bash
# Test Docker access
docker run hello-world
```

### Disk Space Requirements

- **Minimum**: 20GB free space
- **Recommended**: 50GB+ free space
- Docker images and build cache can consume significant space

### Network Requirements

- Access to Docker Hub for pulling base images
- Access to PyPI for Python packages
- Access to GitHub for cloning repositories

## Maintenance

### Regular Cleanup

To prevent disk space issues, regularly clean Docker resources:

```bash
# Remove unused containers, networks, images (keep last 7 days)
docker system prune -a --filter "until=168h"

# Remove unused volumes
docker volume prune

# Check disk usage
docker system df

# Clean runner work directory (if safe)
rm -rf ~/actions-runner/_work/*/*/_temp
```

### Runner Updates

Keep the GitHub Actions runner updated:

```bash
cd ~/actions-runner
sudo ./svc.sh stop

# Remove the runner (get removal token from GitHub: Settings > Actions > Runners > ... > Remove)
./config.sh remove --token YOUR_REMOVAL_TOKEN

# Download new version (check latest at github.com/actions/runner/releases)
curl -o actions-runner-linux-x64-X.X.X.tar.gz -L https://github.com/actions/runner/releases/download/vX.X.X/actions-runner-linux-x64-X.X.X.tar.gz
tar xzf ./actions-runner-linux-x64-X.X.X.tar.gz

# Reconfigure and start (get new token from GitHub: Settings > Actions > Runners > New self-hosted runner)
./config.sh --url https://github.com/YOUR_ORG/YOUR_REPO --token YOUR_TOKEN
sudo ./svc.sh install
sudo ./svc.sh start
```

## Troubleshooting

### Permission Issues

If you encounter permission errors:

1. Ensure your user is in the `docker` group
2. Verify the UID/GID environment variables are set correctly
3. Check that the workspace directory has proper permissions
4. Use the fix script: `./automation/setup/runner/fix-runner-permissions.sh`

**Python Cache Prevention:**
The CI/CD system prevents Python cache issues by:

- Setting `PYTHONDONTWRITEBYTECODE=1` in all containers
- Setting `PYTHONPYCACHEPREFIX=/tmp/pycache` to redirect cache
- Disabling pytest cache via `pytest.ini` configuration (`-p no:cacheprovider`)
- Running containers with proper user permissions
- Using Python 3.13 slim base image for consistency

### Docker Build Failures

1. Check available disk space: `df -h`
2. Clean Docker cache: `docker builder prune`
3. Verify network connectivity to Docker Hub

### Runner Connection Issues

1. Check runner service logs: `sudo journalctl -u actions.runner.YOUR_REPO.YOUR_RUNNER_NAME -f`
2. Verify GitHub token hasn't expired
3. Ensure firewall allows outbound HTTPS connections

### Container-Specific Issues

1. **"Cannot connect to Docker daemon"**:
   ```bash
   # Ensure user is in docker group
   sudo usermod -aG docker $USER
   # Log out and back in
   ```

2. **Permission denied on files created by containers**:
   ```bash
   # Use the fix script
   ./automation/setup/runner/fix-runner-permissions.sh
   ```

3. **Out of space errors**:
   ```bash
   # Check Docker space usage
   docker system df
   # Clean up old images
   docker system prune -a --filter "until=168h"
   ```

## Security Considerations

A self-hosted runner executes whatever a workflow tells it to, on your machine. In this repository that includes AI agents.

### What an agent can reach

- **Claude runs directly on this host**, as the runner user, with permission prompts off. It is not in a container. It can read that user's files, use the network, and use the token in its environment
- **Membership in the `docker` group is equivalent to root.** The setup above adds the runner user to it, so treat an agent on this host as able to become root
- **The `git` and `gh` wrappers are optional.** Workflows use them only if they come first on the runner's `PATH`, and a process can skip them by calling `/usr/bin/git`. Install and [harden](wrapper-guard.md) them

### Recommended setup

1. **Use a dedicated machine or VM** that holds no other credentials or data
2. **Never run the runner as root**
3. **Require approval for workflow runs from all external contributors** (Settings > Actions > General). `pr-validation.yml` has a check that skips forks, but it is part of the workflow file, which a pull request can change
4. **Protect `main`** with required approvals and status checks. See [Protecting main](github-environments.md#protecting-main)
5. **Limit who can push branches.** Workflow files on a branch of this repository run on this machine
6. **Update the runner, Docker, and agent CLIs** regularly

### Turning agents off

Set the repository variable `ENABLE_AGENTS` to anything other than `true`. This stops new agent jobs; tests and linting continue. Jobs already running must be cancelled separately. To stop everything, stop the runner service with `sudo ./svc.sh stop`. See [GitHub Secrets and Variables](github-environments.md).

## Additional Resources

- [GitHub Actions Self-Hosted Runners Documentation](https://docs.github.com/en/actions/hosting-your-own-runners)
- [Docker Security Best Practices](https://docs.docker.com/engine/security/)
- [Linux Security Hardening Guide](https://www.debian.org/doc/manuals/securing-debian-manual/)
