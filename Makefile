.PHONY: help run build install setup site/data test test/full test/db test/kafka test/mail test/ficheros test/auth test/mutation test/snapshots lint check format format/fix audit audit/fix

CARGO := cargo

GREEN  := \033[1;32m
YELLOW := \033[1;33m
CYAN   := \033[1;36m
RED    := \033[1;31m
NC     := \033[0m

help: ## Show available commands
	@echo ""
	@echo "${CYAN}Available targets:${NC}"
	@echo ""
	@grep -E '^[a-zA-Z/]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  ${YELLOW}%-20s${NC} %s\n", $$1, $$2}'
	@echo ""

run: ## Run puerto CLI interactively (puerto new)
	@echo "${GREEN}Running puerto CLI...${NC}"
	$(CARGO) run --bin puerto -- new

build: ## Build puerto binary (release) → target/release/puerto
	@echo "${GREEN}Building puerto...${NC}"
	$(CARGO) build --release --bin puerto
	@echo "Binary: $(shell pwd)/target/release/puerto"

site/data: build ## Refresh what the website shows from this CLI: the terminal, the CLI reference, the compiler capture, the blocks
	@echo "${GREEN}Harvesting the site's data from target/release/puerto...${NC}"
	cd landing && pnpm harvest && pnpm capture:compiler && pnpm bloques

install: ## Install puerto to ~/.cargo/bin
	@echo "${GREEN}Installing puerto...${NC}"
	$(CARGO) install --path crates/cli

setup: ## Install required dev tools (run once after cloning)
	@echo "${CYAN}Setting up development environment...${NC}"
	$(CARGO) install cargo-nextest --locked
	$(CARGO) install cargo-mutants --locked

test: ## Fast structural tests
	@echo "${YELLOW}Running structural tests...${NC}"
	$(CARGO) nextest run --workspace

test/full: ## Slow test: generates real projects, compiles them, runs their internal tests
	@echo "${YELLOW}Running compile matrix (generates + compiles + tests real projects)...${NC}"
	$(CARGO) nextest run --workspace --run-ignored all --test-threads 3

test/snapshots: ## Re-record the generated-output snapshots after an intended change — then read the .snap diff
	INSTA_UPDATE=always $(CARGO) nextest run --workspace -E 'test(/^tests::generated_output::/)'

# The throwaway services listen below 32768: Linux (above 32767), macOS and Windows (above 49151)
# hand the ports above to outgoing connections, and Docker cannot bind one that is in use.
test/db: ## Slow test: generated --db project against a throwaway Postgres + Mailpit (needs Docker + sqlx-cli)
	@echo "${YELLOW}Starting throwaway Postgres on :25432...${NC}"
	@docker run -d --rm --name puerto-test-pg -e POSTGRES_PASSWORD=pg -p 25432:5432 postgres:16-alpine >/dev/null
	@docker run -d --rm --name puerto-test-mailpit-db -p 21026:1025 -p 28026:8025 axllent/mailpit:v1.31.1 >/dev/null
	@until docker exec puerto-test-pg pg_isready -U postgres -q; do sleep 1; done
	@until curl -sf http://localhost:28026/readyz >/dev/null; do sleep 1; done
	PUERTO_TEST_DATABASE_URL=postgres://postgres:pg@localhost:25432 \
	PUERTO_TEST_SMTP_URL=smtp://localhost:21026 PUERTO_TEST_MAILPIT_API=http://localhost:28026 \
		$(CARGO) nextest run --workspace --run-ignored all --test-threads 3 -E 'test(postgres)'; \
		status=$$?; docker stop puerto-test-pg puerto-test-mailpit-db >/dev/null; exit $$status

test/kafka: ## Slow test: the Kafka transport against a throwaway Redpanda (+ Postgres and Mailpit for the generated worker)
	@echo "${YELLOW}Starting throwaway Redpanda on :29092 and Postgres on :25433...${NC}"
	@docker run -d --rm --name puerto-test-redpanda -p 29092:29092 docker.redpanda.com/redpandadata/redpanda:v24.2.7 \
		redpanda start --mode dev-container --smp 1 --kafka-addr PLAINTEXT://0.0.0.0:29092 \
		--advertise-kafka-addr PLAINTEXT://localhost:29092 >/dev/null
	@docker run -d --rm --name puerto-test-pg-kafka -e POSTGRES_PASSWORD=pg -p 25433:5432 postgres:16-alpine >/dev/null
	@until docker exec puerto-test-redpanda rpk cluster health -X brokers=localhost:29092 2>/dev/null | grep -q 'Healthy:.*true'; do sleep 1; done
	@docker run -d --rm --name puerto-test-mailpit-kafka -p 21027:1025 -p 28027:8025 axllent/mailpit:v1.31.1 >/dev/null
	@until docker exec puerto-test-pg-kafka pg_isready -U postgres -q; do sleep 1; done
	@until curl -sf http://localhost:28027/readyz >/dev/null; do sleep 1; done
	PUERTO_TEST_KAFKA_BROKERS=localhost:29092 PUERTO_TEST_DATABASE_URL=postgres://postgres:pg@localhost:25433 \
	PUERTO_TEST_SMTP_URL=smtp://localhost:21027 PUERTO_TEST_MAILPIT_API=http://localhost:28027 \
		$(CARGO) nextest run --workspace --run-ignored all -E 'test(/(^|::)kafka_/)'; \
		status=$$?; docker stop puerto-test-redpanda puerto-test-pg-kafka puerto-test-mailpit-kafka >/dev/null; exit $$status

test/mail: ## Slow test: the SMTP adapter against a throwaway Mailpit (needs Docker)
	@echo "${YELLOW}Starting throwaway Mailpit on :21025 (SMTP) and :28025 (API)...${NC}"
	@docker run -d --rm --name puerto-test-mailpit -p 21025:1025 -p 28025:8025 \
		-e MP_SMTP_ALLOWED_RECIPIENTS='@accepted\.test$$' axllent/mailpit:v1.31.1 >/dev/null
	@until curl -sf http://localhost:28025/readyz >/dev/null; do sleep 1; done
	PUERTO_TEST_SMTP_URL=smtp://localhost:21025 PUERTO_TEST_MAILPIT_API=http://localhost:28025 \
		$(CARGO) test -p puerto-correo --test mailpit -- --ignored; \
		status=$$?; docker stop puerto-test-mailpit >/dev/null; exit $$status

test/ficheros: ## Slow test: the S3 adapter of puerto-ficheros against a throwaway S3Mock (needs Docker)
	@echo "${YELLOW}Starting throwaway S3Mock on :29090 (bucket puerto)...${NC}"
	@docker run -d --rm --name puerto-test-s3 -p 29090:9090 \
		-e COM_ADOBE_TESTING_S3MOCK_STORE_INITIAL_BUCKETS=puerto adobe/s3mock:4.7.0 >/dev/null
	@until curl -sf http://localhost:29090/ >/dev/null; do sleep 1; done
	PUERTO_TEST_S3_BUCKET=puerto AWS_ENDPOINT=http://localhost:29090 AWS_ALLOW_HTTP=true \
		AWS_ACCESS_KEY_ID=puerto AWS_SECRET_ACCESS_KEY=puerto AWS_REGION=us-east-1 \
		$(CARGO) test -p puerto-ficheros --features s3 --test s3 -- --ignored; \
		status=$$?; docker stop puerto-test-s3 >/dev/null; exit $$status

test/auth: ## Slow test: the OIDC adapter and a generated OIDC project against a throwaway Keycloak + Postgres (needs Docker + sqlx-cli)
	@echo "${YELLOW}Starting throwaway Keycloak on :28180 (realms puerto, other) and Postgres on :25434...${NC}"
	@docker run -d --rm --name puerto-test-keycloak -p 28180:8080 \
		-e KC_BOOTSTRAP_ADMIN_USERNAME=admin -e KC_BOOTSTRAP_ADMIN_PASSWORD=admin \
		-v $(CURDIR)/crates/auth/tests/fixtures/keycloak:/opt/keycloak/data/import:ro \
		quay.io/keycloak/keycloak:26.8.0 start-dev --import-realm >/dev/null
	@docker run -d --rm --name puerto-test-pg-auth -e POSTGRES_PASSWORD=pg -p 25434:5432 postgres:16-alpine >/dev/null
	@until curl -sf http://localhost:28180/realms/other/.well-known/openid-configuration >/dev/null; do sleep 1; done
	@until docker exec puerto-test-pg-auth pg_isready -U postgres -q; do sleep 1; done
	PUERTO_TEST_KEYCLOAK_URL=http://localhost:28180 PUERTO_TEST_DATABASE_URL=postgres://postgres:pg@localhost:25434 \
		sh -c '$(CARGO) test -p puerto-auth --test keycloak -- --ignored \
		&& $(CARGO) nextest run -p puerto --run-ignored all -E "test(/(^|::)keycloak_/)"'; \
		status=$$?; docker stop puerto-test-keycloak puerto-test-pg-auth >/dev/null; exit $$status

test/mutation: ## Slow: mutation testing on Puerto's pure logic (see .cargo/mutants.toml)
	@echo "${YELLOW}Running cargo-mutants...${NC}"
	@mkdir -p $(HOME)/.cache/puerto-mutants
	# Each job copies the tree and builds it: on a tmpfs /tmp that runs out of space mid-link. Not
	# under the repository either: there `puerto nuevo` sits in another git repo and skips its
	# `git init` (37.1), and the unmutated tree fails.
	TMPDIR=$(HOME)/.cache/puerto-mutants $(CARGO) mutants --workspace --jobs 3

lint: ## Run clippy with -D warnings
	@echo "${CYAN}Linting code...${NC}"
	$(CARGO) clippy --workspace --all-targets -- -D warnings

check: ## Fast compile check (no binary)
	@echo "${CYAN}Checking code...${NC}"
	$(CARGO) check --workspace

format: ## Check code formatting
	@echo "${CYAN}Checking code formatting...${NC}"
	$(CARGO) fmt --all -- --check

format/fix: ## Fix code formatting
	@echo "${CYAN}Fixing code formatting...${NC}"
	$(CARGO) fmt --all

audit: ## Run security audit on dependencies
	@echo "${CYAN}Running security audit...${NC}"
	$(CARGO) audit

audit/fix: ## Preview security fixes (dry-run)
	@echo "${CYAN}Previewing security fixes (dry-run)...${NC}"
	$(CARGO) audit fix --dry-run
