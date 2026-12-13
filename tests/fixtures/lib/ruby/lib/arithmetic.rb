module Arithmetic
  # @param value [Integer]
  # @param delta [Integer, nil]
  # @param scale [Integer]
  # @param offset [Integer, nil]
  # @return [Integer]
  def self.adjust(value, delta = 3, scale: 2, offset: 5)
    raise ArgumentError, "scale must be positive" if scale <= 0

    (value + (delta || 0)) * scale + (offset || 0)
  end
end
