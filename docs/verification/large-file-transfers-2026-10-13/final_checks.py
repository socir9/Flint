import filecmp
import subprocess

for command in (
    ['ruff', 'format', '--check', '--no-cache', 'src', 'tests', 'migrations'],
    ['ruff', 'check', '--no-cache', 'src', 'tests', 'migrations'],
    ['pyright'],
    ['alembic', 'check'],
    ['python', 'scripts/export_openapi.py', '--output', '/tmp/transfers-openapi.yaml'],
):
    print('CHECK:', ' '.join(command), flush=True)
    subprocess.run(command, check=True)
assert filecmp.cmp('/tmp/transfers-openapi.yaml', '/contracts/openapi.yaml', shallow=False)
print('OpenAPI parity PASS', flush=True)
