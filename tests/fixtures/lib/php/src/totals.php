<?php
declare(strict_types=1);
namespace Fx;

/** @param array<string,int> $counts
 *  @return array<string,int>
 */
function totals(array $counts, ?int $base, int $step=1, string $key='z'): array {
    if ($step < 0) {
        throw new \InvalidArgumentException('negative step');
    }
    $counts[$key] = ($base ?? 0) + $step;
    return $counts;
}
