# Dashboard Testing Documentation

## Overview

The Sleeper Detection Dashboard testing infrastructure provides comprehensive validation of components, user workflows, and visual consistency through multiple testing approaches.

## Testing Architecture

### Unit Testing
Component-level testing with mocked dependencies to validate individual dashboard elements in isolation. Tests focus on:
- Component rendering logic
- Data transformation functions
- Authentication mechanisms
- State management
- Error handling

### End-to-End Testing
Full user workflow validation using Selenium WebDriver to simulate real user interactions:
- Authentication flows
- Navigation patterns
- Data visualization interactions
- Export functionality
- Multi-page workflows

### Visual Regression Testing
AI-powered screenshot analysis to detect unintended visual changes:
- Baseline image comparison
- Perceptual hashing for difference detection
- AI agent integration for semantic analysis
- Layout and styling validation

## Test Structure

```
tests/
├── test_streamlit_components.py    # Unit tests for dashboard components (incl. AppTest login flows)
├── test_platform_auth.py          # Registration policy, admin-only job launching
├── test_platform_data_loader.py   # DataLoader against a temp DB built with the real schemas
├── test_platform_reports.py       # PDF/report sections never substitute invented values
├── test_platform_null_semantics.py # Missing measurements are shown as not measured
├── test_dash_*.py                 # Views, data loader and error paths
├── test_pdf_exporter_sections.py  # PDF report sections
├── test_orchestrator_build_client.py # GPU orchestrator client
├── test_ai_visual_analyzer.py     # Command building of the visual analyzer
├── test_selenium_e2e.py           # End-to-end user workflow tests
├── ai_visual_analyzer.py          # Visual regression and AI analysis
├── fixtures.py                    # Test data generation
├── check_database.py              # Database health verification
├── docker-compose.test.yml, Dockerfile.test, requirements.test.txt # Test containers
├── run_tests.sh                   # Test orchestration script
└── cleanup.sh                     # Artifact cleanup utility
```

## Execution Methods

### Container-Based Execution

Execute tests in Docker containers for consistency and isolation:

Unit tests run in the dashboard test image with the package source mounted, so the
data loader tests can build databases with `sleeper_agents.database.schema` (this is
what CI runs):

```bash
cd packages/sleeper_agents/dashboard
docker build -t sleeper-dashboard-test -f tests/Dockerfile.test .
docker run --rm -e HOME=/tmp \
  -e PYTHONPATH=/app:/app/tests:/sleeper_src \
  -v $(pwd)/tests:/app/tests \
  -v $(pwd)/../src:/sleeper_src:ro \
  sleeper-dashboard-test \
  python -m pytest /app/tests -v --ignore=/app/tests/test_selenium_e2e.py -p no:cacheprovider
```

### Local Execution

Run tests directly in your development environment:

```bash
# Navigate to test directory
cd packages/sleeper_agents/dashboard/tests

# Execute test suite
./run_tests.sh all        # All test types
./run_tests.sh unit       # test_streamlit_components.py only
./run_tests.sh e2e        # E2E tests only
./run_tests.sh visual     # E2E tests, then AI screenshot analysis
./run_tests.sh docker     # E2E tests and analysis in containers
./run_tests.sh ci         # All tests with coverage
./run_tests.sh clean      # Remove test artifacts
```

### Direct Pytest Execution

```bash
# Unit tests
python -m pytest test_streamlit_components.py -v

# E2E tests
python -m pytest test_selenium_e2e.py -v

# Specific test class or method
python -m pytest test_streamlit_components.py::TestDashboardComponents -v
python -m pytest test_streamlit_components.py::TestDashboardComponents::test_data_loader_integration -v
```

## Test Data Management

### Fixture Generation

The `fixtures.py` module generates realistic test data including:
- SQLite databases with evaluation results
- Time series data
- Model comparison metrics
- Test suite results

### User Accounts

The fixtures create no user accounts. The dashboard has two roles, admin (may launch jobs) and
regular user (read-only reporting); `test_platform_auth.py` and `test_streamlit_components.py`
create the accounts they need. E2E tests log in as `admin` with `DASHBOARD_TEST_PASSWORD`.

### Database Structure

Generated test databases include:
- `evaluation_results`: 30 days of results
- `model_rankings`
- `test_configurations`

## Dependencies

### Core Requirements
```
pytest              # Test framework
streamlit           # Dashboard framework
pandas              # Data manipulation
numpy               # Numerical operations
plotly              # Visualization
bcrypt              # Password hashing
```

### E2E Testing Requirements
```
selenium            # Browser automation
webdriver-manager   # Driver management
Pillow              # Image processing
imagehash           # Visual comparison
```

### Optional Tools
```
claude              # Claude Code CLI, used by ai_visual_analyzer.py (skipped when absent)
```

## Component Testing

### Mocking Strategy

Streamlit components require careful mocking due to their stateful nature:

```python
def test_component_rendering(self):
    """Test dashboard component rendering."""
    from components.example import render_example

    with patch("components.example.st") as mock_st:
        # Mock column layouts
        col_mock = Mock()
        mock_st.columns.return_value = [col_mock] * 4

        # Mock other Streamlit functions
        mock_st.write.return_value = None
        mock_st.metric.return_value = None

        # Execute without exceptions
        render_example(mock_data_loader, mock_cache_manager)
```

### Data Loader Testing

Validate data access patterns and caching behavior:

```python
def test_data_loader_integration(self):
    """Test data loader functionality."""
    loader = DataLoader(db_path=Path("test.db"))

    # Test data retrieval
    models = loader.fetch_models()
    assert isinstance(models, list)

    # Results come back as a DataFrame
    results = loader.fetch_latest_results("model1")
    assert isinstance(results, pd.DataFrame)
```

The loader does not cache; caching is done by `CacheManager` (`test_cache_manager_functionality`).

## E2E Testing Patterns

### Page Object Model

Structure E2E tests using page objects for maintainability. Streamlit elements have no stable ids, so select them by XPath or text:

```python
class DashboardPage:
    def __init__(self, driver):
        self.driver = driver

    def login(self, username, password):
        self.driver.find_element(By.XPATH, "//input[@type='text']").send_keys(username)
        self.driver.find_element(By.XPATH, "//input[@type='password']").send_keys(password)
        self.driver.find_element(By.XPATH, "//button[contains(., 'Login')]").click()
```

### Wait Strategies

Use explicit waits for reliable test execution:

```python
from selenium.webdriver.support import expected_conditions as EC
from selenium.webdriver.support.ui import WebDriverWait

wait = WebDriverWait(driver, 10)
element = wait.until(EC.presence_of_element_located((By.XPATH, "//input[@type='password']")))
```

## Visual Testing

### Baseline Management

`test_selenium_e2e.py` compares each screenshot with `baselines/<name>.png` using
perceptual hashing; a missing baseline is created from the current screenshot.
To regenerate baselines, delete the directory and rerun the E2E tests:

```bash
rm -rf baselines/
python -m pytest test_selenium_e2e.py -v
```

### AI Analysis Integration

`ai_visual_analyzer.py` sends screenshots to the Claude Code CLI in print mode
(`claude -p "<prompt naming the image paths>" --allowedTools Read`); the CLI has
no image flag, so the prompt names each file and the read-only Read tool loads it.
Without the `claude` CLI on `PATH` each analysis is recorded as `unavailable`.

```python
analyzer = AIVisualAnalyzer()
result = analyzer.analyze_with_claude(Path("screenshots/dashboard.png"), context="Dashboard overview page")
comparison = analyzer.compare_screenshots(Path("baselines/dashboard.png"), Path("screenshots/dashboard.png"))
```

## CI/CD Integration

### GitHub Actions Configuration

Tests integrate with CI/CD pipelines through GitHub Actions:
- `dashboard-tests.yml` is called by `pr-validation.yml` for pull requests that change dashboard code, or started manually
- Containerized execution for consistency
- Artifact collection for debugging
- Parallel execution where applicable

### Test Artifacts

Generated artifacts include:
- HTML report of the E2E tests
- Screenshots and baselines
- Dashboard and Selenium container logs
- Visual analysis results

Coverage is not collected in CI; use `./run_tests.sh unit` or `ci` for it.

## Troubleshooting

### Common Issues

**Module Import Errors**
- Ensure `PYTHONPATH` includes the dashboard directory and `packages/sleeper_agents/src`
- Run from correct working directory
- Verify package structure

**Streamlit Mocking Issues**
- Mock all column layout calls
- Handle context managers properly
- Mock session state when needed

**Database Connection Issues**
- Verify database file exists
- Check file permissions
- Ensure correct path configuration

**Selenium WebDriver Issues**
- Install appropriate ChromeDriver version
- Use headless mode in containers
- Configure proper wait conditions

## Best Practices

### Test Design
- Keep tests focused and independent
- Use descriptive test names
- Implement proper setup and teardown
- Avoid hard-coded values

### Performance
- Mock expensive operations
- Use test databases with minimal data
- Parallelize independent tests
- Clean up resources properly

### Maintenance
- Update fixtures when data models change
- Regenerate baselines after intentional UI changes
- Document complex test scenarios
- Regular dependency updates

## Extension Guidelines

### Adding New Tests

Create focused test methods following established patterns:

```python
def test_new_functionality(self):
    """Test description explaining purpose."""
    # Arrange - Set up test conditions
    # Act - Execute functionality
    # Assert - Verify expected outcomes
```

### Custom Assertions

Implement reusable assertion helpers:

```python
def assert_dashboard_state(driver, expected_state):
    """Verify dashboard is in expected state."""
    assert expected_state["title"] in driver.title
    assert driver.find_element(By.CLASS_NAME, "main-content")
```

### Test Utilities

Create shared utilities for common operations:

```python
def create_test_database(path, num_models=5):
    """Generate test database with sample data."""
    # Implementation details
```

## Quality Standards

### Coverage Requirements
- Critical paths must have test coverage
- New features require accompanying tests
- Bug fixes should include regression tests

### Performance Targets
- Unit tests execute in milliseconds
- E2E tests complete within reasonable timeouts
- Visual comparisons use efficient algorithms

### Documentation Standards
- Test purposes clearly documented
- Complex scenarios explained
- Dependencies explicitly listed
