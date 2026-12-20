import { createServer, type IncomingMessage } from 'node:http'
import { DatabaseSync } from 'node:sqlite'

class InvalidInput extends Error {}

async function readBook(req: IncomingMessage) {
  let body = ''
  req.setEncoding('utf8')
  for await (const chunk of req) {
    body += chunk
    if (body.length > 65536) throw new InvalidInput('Body too large')
  }
  let value
  try {
    value = JSON.parse(body)
  } catch {
    throw new InvalidInput('Invalid JSON')
  }
  const { title, author, year = null, isbn = null } = value ?? {}
  if (typeof title !== 'string' || !title.trim() ||
      typeof author !== 'string' || !author.trim()) {
    throw new InvalidInput('Title and author must be nonempty strings')
  }
  if (year !== null && !Number.isSafeInteger(year)) throw new InvalidInput('Expected integer year')
  if (isbn !== null && typeof isbn !== 'string') throw new InvalidInput('Expected string ISBN')
  return [title.trim(), author.trim(), year, isbn] as const
}

export function createApi(path: string) {
  const db = new DatabaseSync(path)
  db.exec(`CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL, author TEXT NOT NULL, year INTEGER, isbn TEXT
  )`)

  const server = createServer(async (req, res) => {
    function send(status: number, data: unknown) {
      res.writeHead(status, {'Content-Type': 'application/json'})
      res.end(JSON.stringify(data))
    }
    function missing() {
      send(404, {error: 'Not found'})
    }
    try {
      const { pathname, searchParams } = new URL(req.url!, 'http://localhost')
      const method = req.method
      if (pathname === '/health' && method === 'GET') return send(200, {status: 'ok'})
      const match = /^\/books\/(\d+)$/.exec(pathname)
      if (pathname === '/books') {
        if (method === 'GET') {
          const author = searchParams.get('author')
          return send(200, author === null
            ? db.prepare('SELECT * FROM books ORDER BY id').all()
            : db.prepare('SELECT * FROM books WHERE author = ? ORDER BY id').all(author))
        }
        if (method === 'POST') {
          const fields = await readBook(req)
          const book = db.prepare('INSERT INTO books(title,author,year,isbn) VALUES (?,?,?,?) RETURNING *').get(...fields)!
          res.setHeader('Location', '/books/' + book.id)
          return send(201, book)
        }
        res.setHeader('Allow', 'GET, POST')
      } else if (match) {
        const id = Number(match[1])
        if (!Number.isSafeInteger(id)) return missing()
        if (method === 'GET') {
          const book = db.prepare('SELECT * FROM books WHERE id=?').get(id)
          return book ? send(200, book) : missing()
        }
        if (method === 'PUT') {
          const fields = await readBook(req)
          const book = db.prepare('UPDATE books SET title=?, author=?, year=?, isbn=? WHERE id=? RETURNING *').get(...fields, id)
          return book ? send(200, book) : missing()
        }
        if (method === 'DELETE') {
          const result = db.prepare('DELETE FROM books WHERE id=?').run(id)
          return result.changes ? send(200, {id}) : missing()
        }
        res.setHeader('Allow', 'GET, PUT, DELETE')
      } else if (pathname === '/health') {
        res.setHeader('Allow', 'GET')
      } else return missing()
      send(405, {error: 'Method not allowed'})
    } catch (error) {
      if (error instanceof InvalidInput) return send(400, {error: error.message})
      console.error(error)
      send(500, {error: 'Internal server error'})
    }
  })
  server.once('close', () => db.close())
  return server
}
