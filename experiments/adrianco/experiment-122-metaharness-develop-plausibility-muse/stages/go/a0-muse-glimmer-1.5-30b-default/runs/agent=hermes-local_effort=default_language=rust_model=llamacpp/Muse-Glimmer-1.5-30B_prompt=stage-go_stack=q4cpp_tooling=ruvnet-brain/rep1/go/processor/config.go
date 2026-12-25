package processor

import "fmt"

// Config is the plausibility processor configuration.
type Config struct {
	MaxSeries    int    `mapstructure:"max_series"`
	TableVersion uint16 `mapstructure:"table_version"`
	TableFile    string `mapstructure:"table_file"`
}

func (c *Config) Validate() error {
	if c.MaxSeries < 1 {
		return fmt.Errorf("max_series must be >= 1, got %d", c.MaxSeries)
	}
	return nil
}
