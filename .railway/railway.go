package main

import railway "github.com/railwayapp/railway-go-sdk"

// Own only the wiki's resources, even when the environment contains other partials.
const Partial = "uwu-underground.fans"

const binary = "uwu_underground_fans"

func Railway(ctx railway.Context) railway.Project {
	ctx = railway.NewContext(ctx)
	switch ctx.Environment {
	case "staging", "production":
	default:
		panic("uwu-underground.fans infrastructure supports only staging and production")
	}
	// Wiki content is embedded in the executable, so the service needs no
	// database or volume.
	app := railway.ServiceNamed("uwu-underground.fans", railway.ServiceConfig{
		"build":              "cargo build --release --locked && cp target/release/" + binary + " " + binary,
		"start":              "./" + binary,
		"healthcheck":        "/health",
		"healthcheckTimeout": 300,
		"deploy": map[string]any{
			"restartPolicyType":       "ON_FAILURE",
			"restartPolicyMaxRetries": 10,
		},
		"env": map[string]any{
			"RUST_LOG":                    "info",
			"DEPLOYMENT_ENVIRONMENT":      ctx.Environment,
			"OTEL_EXPORTER_OTLP_ENDPOINT": railway.Preserve(),
			"OTEL_EXPORTER_OTLP_HEADERS":  railway.Preserve(),
			"OTEL_EXPORTER_OTLP_PROTOCOL": railway.Preserve(),
			"OTEL_SERVICE_NAME":           railway.Preserve(),
		},
	})
	return railway.ProjectNamed("uwu-underground.fans", []any{app})
}
