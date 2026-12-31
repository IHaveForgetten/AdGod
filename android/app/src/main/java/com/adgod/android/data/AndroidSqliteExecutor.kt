package com.adgod.android.data

import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import com.adgod.core.data.stats.SqlExecutor
import com.adgod.core.data.stats.SqlRow

class AndroidSqliteExecutor(
    context: Context,
    dbName: String = "adgod_stats.db"
) : SQLiteOpenHelper(context, dbName, null, 1), SqlExecutor {

    override fun onConfigure(db: SQLiteDatabase) {
        super.onConfigure(db)
        runCatching { db.enableWriteAheadLogging() }
    }

    override fun onCreate(db: SQLiteDatabase) {
        // Schema created by StatsSqlStore.initSchema()
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) = Unit

    override fun execBatch(statements: List<String>) {
        val db = writableDatabase
        db.beginTransaction()
        try {
            for (stmt in statements) {
                db.execSQL(stmt)
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    override fun exec(sql: String, args: List<Any?>) {
        val db = writableDatabase
        if (args.isEmpty()) {
            db.execSQL(sql)
        } else {
            db.execSQL(sql, args.toTypedArray())
        }
    }

    override fun execTransactional(statements: List<Pair<String, List<Any?>>>) {
        val db = writableDatabase
        db.beginTransaction()
        try {
            for ((sql, args) in statements) {
                if (args.isEmpty()) {
                    db.execSQL(sql)
                } else {
                    db.execSQL(sql, args.toTypedArray())
                }
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    override fun <T> query(sql: String, args: List<Any?>, mapper: (SqlRow) -> T): List<T> {
        val db = readableDatabase
        val stringArgs = Array(args.size) { i -> args[i]?.toString().orEmpty() }
        val out = ArrayList<T>()
        db.rawQuery(sql, stringArgs).use { cursor ->
            val row = object : SqlRow {
                override fun getString(index: Int): String = if (cursor.isNull(index)) "" else cursor.getString(index)
                override fun getLong(index: Int): Long = if (cursor.isNull(index)) 0L else cursor.getLong(index)
            }
            while (cursor.moveToNext()) {
                out.add(mapper(row))
            }
        }
        return out
    }
}
