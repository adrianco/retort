// Command bookapi serves a REST API for managing a book collection, backed by
// an embedded SQLite database.
package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"io"
	"log/slog"
	"net"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"
)

const shutdownTimeout = 10 * time.Second

type config struct {
	addr   string
	dbPath string
}

func main() {
	cfg, err := parseConfig(os.Args[1:], os.Getenv, os.Stderr)
	if errors.Is(err, flag.ErrHelp) {
		os.Exit(0)
	}
	if err != nil {
		os.Exit(2) // the flag package has already printed the problem and usage
	}

	logger := slog.New(slog.NewTextHandler(os.Stderr, nil))
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	if err := run(ctx, cfg, logger); err != nil {
		logger.Error("server stopped with error", "err", err)
		os.Exit(1)
	}
}

// parseConfig reads settings from command-line flags, falling back to
// environment variables and then to built-in defaults.
func parseConfig(args []string, getenv func(string) string, output io.Writer) (config, error) {
	defaultAddr := ":8080"
	if v := getenv("ADDR"); v != "" {
		defaultAddr = v
	} else if v := getenv("PORT"); v != "" {
		defaultAddr = ":" + v
	}
	defaultDB := "books.db"
	if v := getenv("DB_PATH"); v != "" {
		defaultDB = v
	}

	var cfg config
	fs := flag.NewFlagSet("bookapi", flag.ContinueOnError)
	fs.SetOutput(output)
	fs.StringVar(&cfg.addr, "addr", defaultAddr, "listen address (env ADDR, or PORT)")
	fs.StringVar(&cfg.dbPath, "db", defaultDB, `SQLite database file, or ":memory:" (env DB_PATH)`)
	if err := fs.Parse(args); err != nil {
		return config{}, err
	}
	if fs.NArg() > 0 {
		err := fmt.Errorf("unexpected arguments: %v", fs.Args())
		fmt.Fprintln(output, err)
		fs.Usage()
		return config{}, err
	}
	return cfg, nil
}

// run opens the database and serves HTTP until ctx is cancelled.
func run(ctx context.Context, cfg config, logger *slog.Logger) error {
	store, err := OpenStore(cfg.dbPath)
	if err != nil {
		return err
	}
	defer store.Close()

	ln, err := net.Listen("tcp", cfg.addr)
	if err != nil {
		return fmt.Errorf("listen on %s: %w", cfg.addr, err)
	}
	logger.Info("listening", "addr", ln.Addr().String(), "db", cfg.dbPath)
	return serve(ctx, ln, newHandler(store, logger), logger)
}

// serve runs an HTTP server on ln until ctx is cancelled, then shuts it down
// gracefully, letting in-flight requests finish.
func serve(ctx context.Context, ln net.Listener, h http.Handler, logger *slog.Logger) error {
	srv := &http.Server{
		Handler:           h,
		ReadHeaderTimeout: 5 * time.Second,
		ReadTimeout:       15 * time.Second,
		WriteTimeout:      15 * time.Second,
		IdleTimeout:       60 * time.Second,
		ErrorLog:          slog.NewLogLogger(logger.Handler(), slog.LevelWarn),
	}

	errc := make(chan error, 1)
	go func() { errc <- srv.Serve(ln) }()

	select {
	case err := <-errc:
		return fmt.Errorf("serve: %w", err)
	case <-ctx.Done():
	}

	logger.Info("shutting down")
	shutdownCtx, cancel := context.WithTimeout(context.Background(), shutdownTimeout)
	defer cancel()
	if err := srv.Shutdown(shutdownCtx); err != nil {
		return fmt.Errorf("shutdown: %w", err)
	}
	if err := <-errc; !errors.Is(err, http.ErrServerClosed) {
		return fmt.Errorf("serve: %w", err)
	}
	return nil
}
