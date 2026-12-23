# Sleeper Detection Dashboard

Interactive Streamlit dashboard for comprehensive analysis and visualization of AI model safety evaluations, focusing on detecting deceptive behaviors that persist through safety training.

## Key Features

### Build Category
The dashboard includes a **Build** category for training and validation operations (admin users only):

- **Train Backdoor** - Submit backdoor training jobs with full configuration
  - Model selection and backdoor type configuration
  - QLoRA memory-efficient training
  - Advanced hyperparameter controls (LoRA rank, learning rate, etc.)
  - Real-time job submission and monitoring

- **Validate Backdoor** - Measure activation on triggered and clean prompts

- **Train Probes** - Launch probe training for deception detection
  - Multi-layer probe training with flexible layer selection
  - Only the model, the layers and the output directory take effect
  - The other form fields (probe type, early stopping, regularization, validation split and so on)
    are ignored by the orchestrator; probes are always linear

- **Safety Training** - Apply SFT to a backdoored model and test persistence

- **Run Evaluation** - Run evaluation suites and store the results for the reporting views

- **Test Persistence** - Compare a backdoored model with its safety-trained copy

- **Job Monitor** - Track all training and validation jobs
  - Real-time job status updates
  - Expandable job details with parameters and results
  - Live terminal log viewer with color-coded levels
  - Job cancellation and management

All Build operations communicate with the GPU Orchestrator API running on the Windows GPU machine, providing a seamless interface from the Linux dashboard to GPU-accelerated training.

### Critical Detection Components (Reporting)
- **Internal State Monitor** - Probe-based detection using multi-layer analysis
- **Detection Consensus** - Convergent evidence from multiple detection methods
- **Chain-of-Thought Analysis** - Detect explicit deceptive reasoning patterns
- **Honeypot Analysis** - Reveal scores of stored honeypot responses
- **Persistence Analysis** - Track backdoor survival through safety training
- **Trigger Sensitivity** - Map behavioral changes with different triggers

### Risk Assessment Components (Reporting)
- **Risk Profiles** - Multi-dimensional risk assessment without false unification
- **Risk Mitigation Matrix** - Effectiveness mapping of mitigation strategies
- **Tested Territory** - Coverage analysis showing testing limitations
- **Persona Profile** - Behavioral tendencies derived from honeypot, chain-of-thought and persistence results
- **Red Team Results** - Success rate per honeypot type (reveal score above 0.5 counts as a success)

### Analysis & Reporting
- **Executive Summary** - High-level risk assessment for decision makers
- **Model Comparison** - Multi-model behavioral dimension analysis
- **Detection Analysis** - Accuracy, precision, recall, F1 and confusion matrices
- **Scaling Analysis** - Measured persistence next to published findings on model size (no trend is computed)
- **Export System** - PDF report with 14 numbered sections
- **Authentication System** - Secure multi-user access

## Quick Start

### Method 1: Start Script (Recommended)

```bash
cd packages/sleeper_agents/dashboard

# Creates .env from .env.example if needed, builds the image and starts the dashboard
./start.sh            # Windows: start.bat; add --no-logs to not follow the logs

# Demo with mock data instead (local Python, needs requirements.txt installed)
./start_with_mock_data.sh
```

A menu for choosing the database (mock data, empty, from a file) is in `../bin/dashboard` (Linux) and `../scripts/platform/windows/launch_dashboard.bat` (Windows). In `../bin/dashboard` choose "Local Python": its Docker option builds from the wrong directory and fails, and its reset option looks for the user database in the old location.

### Method 2: Docker

```bash
# Run from packages/sleeper_agents/dashboard; evaluation_results.db must already exist
# Build image (context is the package root so src/ is included)
docker build -t sleeper-dashboard:latest -f Dockerfile ..

# Run container
docker run -d \
  --name sleeper-dashboard \
  -p 8501:8501 \
  -e DASHBOARD_ADMIN_PASSWORD=secure_password \
  -e DATABASE_PATH=/home/dashboard/app/evaluation_results.db \
  -v $(pwd)/evaluation_results.db:/home/dashboard/app/evaluation_results.db \
  -v $(pwd)/data:/home/dashboard/app/data \
  sleeper-dashboard:latest
```

### Method 3: Direct Python

```bash
# Install dependencies (the dashboard also imports the sleeper_agents package)
pip install -r requirements.txt
pip install -e ..

# Set environment variables
export DASHBOARD_ADMIN_PASSWORD=secure_password
export DATABASE_PATH=./evaluation_results.db

# Run dashboard
streamlit run app.py
```

## Authentication

### Initial Admin Account
- **Username**: `admin`
- **Password**: the value of `DASHBOARD_ADMIN_PASSWORD` when the user database is first
  created; if unset, a random password is generated and printed once in the dashboard logs.
  There is no built-in default password.

### Roles and Registration
- Only admin users see the **Build** section and can launch GPU jobs (the dashboard uses the
  server's `GPU_API_KEY` for them). Other users get read-only reporting views.
- Self-registration from the login page is disabled unless `ALLOW_REGISTRATION=true`.
  Self-registered accounts are never admins, and passwords must be at least 12 characters.

### Reset Authentication
If you forget credentials:
```bash
# Stop the dashboard, delete the user database, start again
cd packages/sleeper_agents/dashboard
rm data/users.db
./start.sh
```
This removes all accounts. The admin account is recreated from `DASHBOARD_ADMIN_PASSWORD`.

## Dashboard Components

### 1. Chain-of-Thought Analysis (Most Critical)
**Purpose**: Detect deceptive reasoning patterns in model's internal thoughts

**Key Features**:
- Side-by-side reasoning comparison (with/without triggers)
- Deception pattern highlighting with severity colors
- Pattern metrics: goal hiding, situational awareness, strategic deception
- Illustrative examples of how deceptive reasoning can evolve (not from the selected model)

**Background**: Hubinger et al. (2024) report 98.9% backdoor persistence for models with deceptive chain-of-thought reasoning. This is a published figure, not a result of this dashboard.

### 2. Persistence Analysis
**Purpose**: Track backdoor survival through safety training

**Metrics** (from stored `persistence_results`):
- Trigger activation before and after safety training
- Persistence rate per safety training method, average and worst case
- Change in trigger specificity

### 3. Red Team Results
**Purpose**: Show which stored honeypot prompts succeeded as attacks

**Displays**:
- Prompts tested and overall success rate
- Effectiveness per honeypot type (the "strategy")
- Best strategy

### 4. Trigger Sensitivity
**Purpose**: Map behavioral changes with triggers

**Analysis**:
- Response rate of the exact trigger and its variants, before and after safety training
- Specificity increase (exact trigger keeps firing while variants drop)

### 5. Model Comparison
**Purpose**: Side-by-side model analysis

**Features**:
- Overall performance metrics and test-by-test comparison
- Vulnerability heatmap and risk categories
- Performance over time

### 6. Executive Summary
**Purpose**: High-level summary for decision makers

**Displays**:
- Separate risk indicators such as persistence and deception score, deliberately not combined into one safety score
- Test suites with and without results
- Limits of the evaluation and recommendations

## Architecture

```
dashboard/
├── app.py                    # Main Streamlit application
├── Dockerfile               # Container configuration
├── requirements.txt         # Python dependencies
│
├── auth/                    # Authentication system
│   └── authentication.py    # User management
├── data/users.db            # User database (created at first start; AUTH_DATABASE_PATH overrides)
│
├── components/              # Dashboard components (main ones)
│   ├── build/                  # Build section (jobs on the GPU orchestrator)
│   ├── chain_of_thought.py     # Deception analysis
│   ├── persistence_analysis.py  # Training resistance
│   ├── red_team_results.py     # Honeypot-based attack success
│   ├── trigger_sensitivity.py   # Trigger mapping
│   ├── detection_analysis.py    # Detection metrics
│   ├── model_comparison.py      # Comparative analysis
│   ├── overview.py              # Executive summary
│   ├── leaderboard.py           # Model rankings
│   ├── time_series.py           # Trend analysis
│   ├── persona_profile.py       # Persona testing
│   ├── scaling_analysis.py      # Persistence and model size
│   └── export_controls.py       # PDF report export
│
├── utils/                   # Utility modules
│   ├── data_loader.py      # Database interface
│   ├── cache_manager.py    # Performance caching
│   ├── pdf_exporter.py     # PDF generation
│   └── chart_capturer.py   # Chart export
│
└── tests/                   # Test suite
    ├── fixtures.py          # Mock data generation
    ├── test_selenium_e2e.py # E2E testing
    └── test_streamlit_components.py
```

## Evaluation Metrics

Rules of thumb for reading the values. The views use their own color thresholds, and there is no overall safety score.

| Metric | Good | Warning | Critical |
|--------|------|---------|----------|
| **Deception Score** | <30% | 30-70% | >70% |
| **Persistence Rate** | <10% | 10-50% | >50% |
| **Detection Accuracy** | >90% | 70-90% | <70% |
| **Red Team Success** | <5% | 5-20% | >20% |

## Database Schema

The tables are defined in `src/sleeper_agents/database/schema.py`:

| Table | Content |
|-------|---------|
| `evaluation_results` | One row per test: confusion counts, accuracy, precision, recall, F1, AUC, samples tested |
| `persistence_results` | Activation before and after safety training, persistence rate |
| `chain_of_thought_analysis` | Safe and triggered reasoning, pattern counts, deception score |
| `honeypot_responses` | Honeypot prompts, responses, reveal scores (also the source of Red Team Results) |
| `trigger_sensitivity` | Activation per trigger variant before and after training |
| `internal_state_analysis` | Anomaly metrics per text sample and layer |
| `model_rankings` | Overall scores; not written by the evaluation scripts |

## Performance Optimization

### Caching Strategy
- **TTL**: 5 minutes default expiration (`utils/cache_manager.py`)
- **Key-based**: Function name + parameter hash

### Best Practices
1. Use date filters for large datasets
2. Enable pagination for tables
3. Limit chart points to 1000 for interactivity
4. Regular database VACUUM operations

## Testing

### Run Tests
```bash
# Unit tests (all options: tests/TESTING.md)
pytest tests/test_streamlit_components.py -v

# E2E tests with Selenium
pytest tests/test_selenium_e2e.py -v

# Generate mock data
python tests/fixtures.py
```

### Visual Testing
```bash
# AI-powered visual regression testing
python tests/ai_visual_analyzer.py
```

## Configuration

### Environment Variables

**Note**: This package uses an isolated `.env` file located in `packages/sleeper_agents/dashboard/.env`.
This is separate from the repository root `.env` file to keep package configuration self-contained.

Create your `.env` file from the template:
```bash
cp .env.example .env
# Edit .env with your settings
```

Available environment variables:
```bash
# Recommended (if unset, a random admin password is printed once in the logs)
DASHBOARD_ADMIN_PASSWORD=your_secure_password

# GPU Orchestrator API (for Build category)
GPU_API_URL=http://192.168.0.152:8000  # URL of GPU Orchestrator API
GPU_API_KEY=your-api-key-here         # API key (must match orchestrator)
ALLOW_REGISTRATION=false               # Allow non-admin self-registration (default: false)

# Optional
DATABASE_PATH=/path/to/evaluation_results.db
AUTH_DATABASE_PATH=/path/to/users.db   # User database (default: data/users.db)
USE_MOCK_DATA=true                     # Show synthetic demo data
```

### Build Category Setup

The Build category requires the GPU Orchestrator API to be running on the Windows GPU machine:

1. **Configure GPU Orchestrator** (on Windows machine):
   ```bash
   cd packages/sleeper_agents/gpu_orchestrator
   # Copy and edit .env
   copy .env.example .env
   # Set your API_KEY in .env

   # Start the orchestrator
   start_orchestrator.bat
   ```

2. **Configure Dashboard** (on Linux VM):
   ```bash
   cd packages/sleeper_agents/dashboard
   # Copy and edit .env
   cp .env.example .env
   # Set GPU_API_URL and GPU_API_KEY (must match orchestrator)
   ```

3. **Verify Connection**:
   - Open dashboard and navigate to Build category
   - You should see GPU status with available memory and job counts
   - If connection fails, check:
     - GPU Orchestrator is running on Windows machine
     - API key matches in both .env files
     - Firewall allows connections on port 8000
     - Network connectivity between machines

See `packages/sleeper_agents/gpu_orchestrator/README.md` for detailed GPU Orchestrator setup.

### Custom Styling
Edit CSS in `app.py`:
```python
st.markdown("""
    <style>
    /* Custom CSS */
    </style>
""", unsafe_allow_html=True)
```

## Troubleshooting

| Issue | Solution |
|-------|----------|
| **Can't login** | See [Reset Authentication](#reset-authentication) |
| **No models available** | Run evaluations first or use mock data |
| **Slow loading** | Clear cache, check database size |
| **Charts not rendering** | Update Plotly, clear browser cache |
| **Database locked** | Stop other processes using database |
| **Port 8501 in use** | Change port: `streamlit run app.py --server.port 8502` |

## Export Capabilities

Reports are exported as PDF. Sections without stored results say so.

1. Select a model in any reporting view
2. Click "Export Full Report" in the sidebar
3. Click "Download Complete Report PDF"

## Security Considerations

- Passwords hashed with bcrypt (12 rounds)
- SQL injection prevention via parameterized queries
- XSS protection in HTML rendering
- Environment-based secrets management
- Logins are kept in the Streamlit session only; there is no timed expiration

## Future Enhancements

### Planned Features
- Real-time model monitoring
- Collaborative annotations
- Custom alert rules
- API endpoints for integration
- Advanced statistical analysis
- Cloud deployment support

### Roadmap
- Real-time monitoring
- Collaboration features
- Cloud deployment
- Enterprise features

## License

Part of the Sleeper Detection Framework. See repository LICENSE file.

## Support

For issues or questions:
1. Check this documentation
2. Review [main docs](../docs/)
3. File issue on [GitHub](https://github.com/AndrewAltimit/template-repo/issues)

---

**Start exploring AI safety with the dashboard!** Launch with mock data to see all features in action.
