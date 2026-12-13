package main

import (
	"testing"

	railway "github.com/railwayapp/railway-go-sdk"
)

func TestEnvironments(t *testing.T) {
	for _, environment := range []string{"staging", "production"} {
		t.Run(environment, func(t *testing.T) {
			project := Railway(railway.Context{Environment: environment})
			if len(project.Resources) != 1 {
				t.Fatalf("expected only the app service, got %d resources", len(project.Resources))
			}
			app, ok := project.Resources[0].(railway.Service)
			if !ok {
				t.Fatalf("expected a service, got %T", project.Resources[0])
			}
			graph := app.Graph()
			build := graph["build"].(map[string]any)
			if build["buildCommand"] != "cargo build --release --locked && cp target/release/uwu_underground_fans uwu_underground_fans" {
				t.Fatalf("unexpected build command: %v", build["buildCommand"])
			}
			deploy := graph["deploy"].(map[string]any)
			if deploy["startCommand"] != "./uwu_underground_fans" || deploy["healthcheckPath"] != "/health" {
				t.Fatalf("unexpected deploy settings: %v", deploy)
			}
			variables := graph["variables"].(map[string]any)
			if variables["DEPLOYMENT_ENVIRONMENT"].(map[string]any)["value"] != environment {
				t.Fatalf("telemetry environment must match: %v", variables["DEPLOYMENT_ENVIRONMENT"])
			}
		})
	}
}

func TestUnknownEnvironmentRejected(t *testing.T) {
	defer func() {
		if recover() == nil {
			t.Fatal("expected an unknown environment to be rejected")
		}
	}()
	Railway(railway.Context{Environment: "preview"})
}
