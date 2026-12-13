package units

object IntStep {
    @JvmStatic
    fun increment(value: Int?): Int? = value?.plus(1)
}
