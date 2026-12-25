{{/*
The Postgres of the database (database.yaml), which also has the tools to ask it
whether it is up. The major version is that of SKALI_POSTGRES_MAJOR in
scripts/lib.sh.
*/}}
{{- define "skali.postgresImage" -}}
ghcr.io/cloudnative-pg/postgresql:17.12-202612210809-standard-trixie
{{- end }}

{{/*
What runs skali in a pod: the image, the database and the settings. Every
container that runs `skali` includes it, so that they all have the same.
*/}}
{{- define "skali.program" -}}
image: {{ .Values.images.program | quote }}
env:
  # `serve` listens on all of the pod's addresses; by default only on its own
  - name: SKALI_ADDR
    value: "0.0.0.0:8080"
  # written by CloudNativePG, with the password it made up (database.yaml)
  - name: SKALI_DATABASE_URL
    valueFrom:
      secretKeyRef:
        name: database-app
        key: uri
  - name: SKALI_PUBLIC_URL
    value: {{ printf "https://%s" .Values.address | quote }}
  - name: SKALI_ENVIRONMENT
    value: production
  # Traefik puts the client's address there
  - name: SKALI_CLIENT_IP_HEADER
    value: X-Forwarded-For
  - name: SKALI_LOG_FORMAT
    value: json
  - name: SKALI_LOG
    value: {{ .Values.logLevel | quote }}
securityContext:
  allowPrivilegeEscalation: false
  capabilities:
    drop: ["ALL"]
{{- end }}
