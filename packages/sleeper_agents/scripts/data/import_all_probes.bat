@echo off
REM Import the published deception-probe results into the dashboard database.
REM Reads the seed-42 runs stored in docs\results\2026-09-regeneration.

setlocal
cd /d "%~dp0..\.."

python scripts\data\import_probes.py ^
    --db-path dashboard\evaluation_results.db ^
    --from-results docs\results\2026-09-regeneration\deception_probes
if errorlevel 1 (
    echo ERROR: Import failed
    exit /b 1
)

echo.
echo Import complete. The dashboard shows the results at http://localhost:8501
endlocal
