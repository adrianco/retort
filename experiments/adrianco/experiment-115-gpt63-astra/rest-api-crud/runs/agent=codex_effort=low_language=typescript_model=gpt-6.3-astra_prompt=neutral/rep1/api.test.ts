import { test, type TestContext } from 'node:test'
import assert from 'node:assert/strict'
import { IncomingMessage, ServerResponse } from 'node:http'
import { Socket } from 'node:net'
import { createApi } from './api.ts'

function client(t: TestContext) {
  const server = createApi(':memory:')
  t.after(() => { server.close() })
  return async (path: string, status = 200, method = 'GET', data?: unknown) => {
    const req = new IncomingMessage(new Socket())
    req.url = path
    req.method = method
    if (data !== undefined) req.push(Buffer.from(JSON.stringify(data)))
    req.push(null)
    const res = new ServerResponse(req)
    const body = await new Promise<string>(resolve => {
      res.end = (chunk?: unknown) => {
        resolve(String(chunk))
        return res
      }
      server.emit('request', req, res)
    })
    assert.equal(res.statusCode, status)
    return JSON.parse(body)
  }
}

const book = {title: 'Dune', author: 'Frank Herbert', year: 1965, isbn: '0441172717'}

test('health check', async t => {
  const request = client(t)
  assert.deepEqual(await request('/health'), {status: 'ok'})
})

test('create, read, replace and delete', async t => {
  const request = client(t)
  const created = {id: 1, ...book}
  assert.deepEqual(await request('/books', 201, 'POST', book), created)
  assert.deepEqual(await request('/books/1'), created)
  const update = {title: 'Dune Messiah', author: book.author}
  const expected = {id: 1, ...update, year: null, isbn: null}
  assert.deepEqual(await request('/books/1', 200, 'PUT', update), expected)
  assert.deepEqual(await request('/books/1'), expected)
  await request('/books/1', 200, 'DELETE')
  await request('/books/1', 404)
  await request('/books/1', 404, 'DELETE')
  await request('/books/1', 404, 'PUT', book)
})

test('list all or filter by author', async t => {
  const request = client(t)
  const first = await request('/books', 201, 'POST', book)
  const second = await request('/books', 201, 'POST', {title: 'Kindred', author: 'Octavia Butler'})
  assert.deepEqual(await request('/books'), [first, second])
  assert.deepEqual(await request('/books?author=Frank+Herbert'), [first])
  assert.deepEqual(await request('/books?author=Unknown'), [])
})

test('invalid writes leave the collection unchanged', async t => {
  const request = client(t)
  for (const data of [{title:'A'}, {author:'B'}, {...book, title:' '}, {...book, year:'x'}]) {
    await request('/books', 400, 'POST', data)
  }
  assert.deepEqual(await request('/books'), [])
  const saved = await request('/books', 201, 'POST', book)
  await request('/books/1', 400, 'PUT', {...book, author: ''})
  assert.deepEqual(await request('/books/1'), saved)
})
