# CI

`ci.yml.template` is the GitHub Actions definition (Linux test + Windows MSVC
DLL build). The pushing GitHub App lacks the `workflows` permission, so a
maintainer enables it manually:

```bash
mkdir -p .github/workflows && cp ci/ci.yml.template .github/workflows/ci.yml
git add .github/workflows/ci.yml && git commit -m "ci: enable workflow" && git push
```
