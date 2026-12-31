package com.adgod.core.data.stats

interface SqlExecutor {
    fun execBatch(statements: List<String>)
    fun exec(sql: String, args: List<Any?> = emptyList())
    fun execTransactional(statements: List<Pair<String, List<Any?>>>) {
        for ((sql, args) in statements) {
            exec(sql, args)
        }
    }
    fun <T> query(sql: String, args: List<Any?> = emptyList(), mapper: (SqlRow) -> T): List<T>
}

interface SqlRow {
    fun getString(index: Int): String
    fun getLong(index: Int): Long
}
