package main

import (
	"context"
	"errors"
	"flag"
	"io"
	"log/slog"
	"net"
	"net/http"
	"testing"
	"time"
)

func TestParseConfig(t *testing.T) {
	env := func(m map[string]string) func(string) string {
		return func(k string) string { return m[k] }
	}
	tests := []struct {
		name string
		args []string
		env  map[string]string
		want config
	}{
		{"defaults", nil, nil, config{addr: ":8080", dbPath: "books.db"}},
		{"PORT env", nil, map[string]string{"PORT": "9000"}, config{addr: ":9000", dbPath: "books.db"}},
		{"ADDR beats PORT", nil, map[string]string{"ADDR": "127.0.0.1:7000", "PORT": "9000"}, config{addr: "127.0.0.1:7000", dbPath: "books.db"}},
		{"DB_PATH env", nil, map[string]string{"DB_PATH": "/tmp/x.db"}, config{addr: ":8080", dbPath: "/tmp/x.db"}},
		{"flags beat env", []string{"-addr", ":1234", "-db", ":memory:"},
			map[string]string{"ADDR": ":7000", "DB_PATH": "/tmp/x.db"}, config{addr: ":1234", dbPath: ":memory:"}},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got, err := parseConfig(tt.args, env(tt.env), io.Discard)
			if err != nil {
				t.Fatalf("parseConfig: %v", err)
			}
			if got != tt.want {
				t.Errorf("parseConfig = %+v, want %+v", got, tt.want)
			}
		})
	}

	if _, err := parseConfig([]string{"-nope"}, env(nil), io.Discard); err == nil {
		t.Error("unknown flag: want error")
	}
	if _, err := parseConfig([]string{"extra"}, env(nil), io.Discard); err == nil {
		t.Error("positional argument: want error")
	}
	if _, err := parseConfig([]string{"-h"}, env(nil), io.Discard); !errors.Is(err, flag.ErrHelp) {
		t.Errorf("-h: err = %v, want flag.ErrHelp", err)
	}
}

// TestServeGracefulShutdown runs the real server loop on a TCP port, makes a
// request, then cancels the context and expects a clean, prompt exit.
func TestServeGracefulShutdown(t *testing.T) {
	store := openTestStore(t, ":memory:")
	logger := slog.New(slog.NewTextHandler(io.Discard, nil))

	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan error, 1)
	go func() { done <- serve(ctx, ln, newHandler(store, logger), logger) }()

	resp, err := http.Get("http://" + ln.Addr().String() + "/health")
	if err != nil {
		t.Fatalf("GET /health: %v", err)
	}
	resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("GET /health status = %d", resp.StatusCode)
	}

	cancel()
	select {
	case err := <-done:
		if err != nil {
			t.Fatalf("serve returned %v, want nil", err)
		}
	case <-time.After(5 * time.Second):
		t.Fatal("serve did not return after context cancellation")
	}

	if _, err := http.Get("http://" + ln.Addr().String() + "/health"); err == nil {
		t.Error("server still accepting connections after shutdown")
	}
}

func TestRunFailsOnBadDatabasePath(t *testing.T) {
	logger := slog.New(slog.NewTextHandler(io.Discard, nil))
	cfg := config{addr: "127.0.0.1:0", dbPath: t.TempDir() + "/missing-dir/books.db"}
	if err := run(context.Background(), cfg, logger); err == nil {
		t.Error("run with unopenable database: want error")
	}
}
