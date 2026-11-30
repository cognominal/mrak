# mrak's make targets, included from the upstream Makefile by one `-include mrak.mk`
# line (ADR mrak-0002).

.PHONY: mrak-test mrak-sync-rak-tests

mrak-test:
	scripts/mrak/test.sh

mrak-sync-rak-tests:
	scripts/mrak/sync-rak-tests.sh
