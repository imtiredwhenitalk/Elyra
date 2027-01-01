"""Run the production topology as an isolated, loopback-only Compose project."""
import argparse
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
COMPOSE = ROOT / "infrastructure/deployment/docker-compose.prod.yml"
LOCAL = ROOT / ".deploy/.env.local"


def local_config():
    return (f"POSTGRES_PASSWORD={secrets.token_hex(32)}\n"
            f"ELYRA_JWT_SECRET={secrets.token_hex(32)}\n")


def validate(config):
    services = config["services"]
    if config["name"] != "elyra-local" or set(services) != {"api", "web", "postgres"}:
        raise ValueError("Unexpected local services")
    if any(services[name].get("ports") for name in ("api", "postgres")):
        raise ValueError("Internal ports must stay private")
    ports = services["web"]["ports"]
    if len(ports) != 1 or ports[0].get("host_ip") != "127.0.0.1" or str(
            ports[0]["published"]) != "8080" or ports[0]["target"] != 80:
        raise ValueError("Expected a single loopback HTTP port")
    if services["api"]["environment"].get("ELYRA_SMTP_HOST"):
        raise ValueError("Local stack must not use a mail relay")


def compose(env_file, start=False, program=None, tls_check=False):
    # Shell variables take precedence over --env-file. Never inherit production settings.
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(
        ("COMPOSE_", "ELYRA_", "POSTGRES_", "WEB_", "DOCKER_HOST", "DOCKER_CONTEXT"))}
    env.update(WEB_BIND="127.0.0.1", WEB_PORT="8080", ELYRA_DOMAIN="",
               ELYRA_CORS_ORIGINS="http://127.0.0.1:8080")
    command = [*(program or ["docker", "--context", "default", "compose"]),
               "--project-name", "elyra-local", "--env-file", str(env_file),
               "-f", str(COMPOSE)]
    if tls_check:
        if start:
            raise ValueError("The TLS fixture is validation-only")
        # Reserved DNS name. Never start Caddy or request a certificate for it.
        env.update(ELYRA_DOMAIN="cloud.test", ELYRA_CORS_ORIGINS="https://cloud.test")
        command.extend(["--profile", "tls"])
    result = subprocess.run(command + ["config", "--format", "json"], env=env,
                            capture_output=True, check=True)
    config = json.loads(result.stdout)
    if tls_check:
        edge = config["services"].pop("caddy")
        ports = {(int(p["published"]), p["protocol"]) for p in edge["ports"]}
        if ports != {(80, "tcp"), (443, "tcp"), (443, "udp")}:
            raise ValueError("Unexpected Caddy ports")
        if edge["environment"]["ELYRA_DOMAIN"] != env["ELYRA_DOMAIN"]:
            raise ValueError("Domain missing from TLS profile")
    validate(config)
    if start:
        subprocess.run(command + ["up", "--build", "-d", "--wait"], env=env, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--start", action="store_true", help="Build and start on loopback")
    parser.add_argument("--compose", type=Path, help="Standalone Compose binary for validation only")
    args = parser.parse_args()
    if args.start and args.compose:
        parser.error("--compose is only supported for validation")
    if args.start:
        LOCAL.parent.mkdir(mode=0o700, exist_ok=True)
        if not LOCAL.exists():
            fd = os.open(LOCAL, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
            with os.fdopen(fd, "w", encoding="ascii") as output:
                output.write(local_config())
        compose(LOCAL, start=True)
        print("Local API ready at http://127.0.0.1:8080/api")
    else:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "local.env"
            path.write_text(local_config(), encoding="ascii")
            program = [str(args.compose.resolve(strict=True))] if args.compose else None
            compose(path, program=program)
            compose(path, program=program, tls_check=True)
        print("Local and TLS topologies validated. No containers started.")


if __name__ == "__main__":
    main()
