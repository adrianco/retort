import { createApi } from './api.ts'

const port = Number(process.env.PORT ?? 3000)
createApi(process.env.DB_PATH ?? 'books.sqlite').listen(port, () => {
  console.log(`Books API listening on port ${port}`)
})
