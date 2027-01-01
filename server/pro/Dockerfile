# The Jellyfesh Pro server for a NAS (ADR-0058): Node's own small image and one file, which
# `npm run build:nas` makes first. Nothing is installed or run while the image is built, so one
# machine makes it for x64 and Arm64. .github/workflows/pro-server.yml publishes it as
# ghcr.io/zodiacals/jellyfesh-pro-server; docs/pro-server.md says how to run it.
#
#   npm run build:nas && docker build -t jellyfesh-pro-server .

FROM node:26-alpine
LABEL org.opencontainers.image.title="Jellyfesh Pro server" \
      org.opencontainers.image.description="Signs devices in with Jellyfesh Pro codes and accounts, on a machine of your own" \
      org.opencontainers.image.documentation="https://github.com/ZodiaCALs/jellyfesh/blob/main/docs/pro-server.md"
ENV NODE_ENV=production JF_PRO_DATA=/data
COPY dist/jellyfesh-pro-server.mjs /app/
# Its one folder: the database and the key. A volume made for it is the user's below; a folder of the
# NAS becomes it when the container starts as root, which the compose files do (src/nas/folder.ts).
COPY --chown=node:node dist/data /data
VOLUME /data
USER node
EXPOSE 8787
HEALTHCHECK --interval=60s --timeout=10s --start-period=15s CMD ["wget", "-q", "-O", "/dev/null", "http://127.0.0.1:8787/"]
ENTRYPOINT ["node", "/app/jellyfesh-pro-server.mjs"]
