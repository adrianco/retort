import { createApp } from './app';
import { getDb } from './db';

const PORT = parseInt(process.env.PORT || '3000', 10);

// Initialize database on startup
getDb();

const app = createApp();

app.listen(PORT, () => {
  console.log(`Book API server running on port ${PORT}`);
  console.log(`Health check: http://localhost:${PORT}/health`);
});